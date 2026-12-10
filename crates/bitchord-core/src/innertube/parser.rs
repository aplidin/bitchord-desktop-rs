use serde_json::Value;

use crate::models::{
    ArtistPageData, ArtistRef, BrowseItemKind, CollectionPageData, HomePageData, HomeShelf,
    SearchResultData, SearchSection, SearchSuggestionsData, ShelfItem, ShelfLayout, Song,
};

fn runs_text(val: Option<&Value>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.to_string();
    }
    let Some(runs) = v.get("runs").and_then(Value::as_array) else {
        return String::new();
    };
    let mut out = String::new();
    for r in runs {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            out.push_str(t);
        }
    }
    out.trim().to_string()
}

fn best_thumbnail(val: Option<&Value>, prefer_size: u32) -> Option<String> {
    let thumbs = val?
        .get("thumbnails")
        .and_then(Value::as_array)
        .or_else(|| {
            val?
                .get("musicThumbnailRenderer")?
                .get("thumbnail")?
                .get("thumbnails")
                .and_then(Value::as_array)
        })
        .or_else(|| {
            val?
                .get("croppedSquareThumbnailRenderer")?
                .get("thumbnail")?
                .get("thumbnails")
                .and_then(Value::as_array)
        })?;

    let raw = thumbs
        .iter()
        .max_by_key(|t| t.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|t| t.get("url").and_then(Value::as_str))?;

    Some(upgrade_thumbnail_url(raw, prefer_size))
}

fn upgrade_thumbnail_url(url: &str, size: u32) -> String {
    if url.contains("lh3.googleusercontent.com") {
        if let Some(idx) = url.rfind('=') {
            return format!("{}=w{size}-h{size}-l90-rj", &url[..idx]);
        }
    }
    if url.starts_with("//") {
        return format!("https:{url}");
    }
    url.to_string()
}

fn parse_duration_secs(text: &str) -> Option<u64> {
    let cleaned = text.trim();
    if cleaned.is_empty() || !cleaned.contains(':') {
        return None;
    }
    let parts: Vec<u64> = cleaned
        .split(':')
        .map(|p| p.trim().parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    match parts.as_slice() {
        [m, s] => Some(m * 60 + s),
        [h, m, s] => Some(h * 3600 + m * 60 + s),
        _ => None,
    }
}

fn has_explicit_badge(renderer: &Value) -> bool {
    let Some(badges) = renderer.get("badges").and_then(Value::as_array) else {
        return false;
    };
    badges.iter().any(|b| {
        b.pointer("/musicInlineBadgeRenderer/icon/iconType")
            .and_then(Value::as_str)
            == Some("MUSIC_EXPLICIT_BADGE")
    })
}

fn collect_renderers<'a>(root: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match root {
        Value::Object(map) => {
            if let Some(found) = map.get(name) {
                out.push(found);
            }
            for v in map.values() {
                collect_renderers(v, name, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_renderers(v, name, out);
            }
        }
        _ => {}
    }
}

fn classify_browse_id(browse_id: &str, subtitle_hint: &str) -> BrowseItemKind {
    if browse_id.starts_with("UC") {
        return BrowseItemKind::Artist;
    }
    if browse_id.starts_with("MPRE") || browse_id.starts_with("OLAK") {
        if subtitle_hint.to_lowercase().contains("single") {
            return BrowseItemKind::Single;
        }
        return BrowseItemKind::Album;
    }
    if browse_id.starts_with("VL") || browse_id.starts_with("PL") || browse_id.starts_with("RD") {
        if browse_id.starts_with("RD") {
            return BrowseItemKind::Radio;
        }
        return BrowseItemKind::Playlist;
    }
    if browse_id.starts_with("FEmusic_moods_and_genres") {
        return BrowseItemKind::MoodGenre;
    }
    BrowseItemKind::Playlist
}

fn extract_artists_and_album(runs: &[Value]) -> (Vec<ArtistRef>, Option<(String, Option<String>)>, Option<String>) {
    let mut artists = Vec::new();
    let mut album: Option<(String, Option<String>)> = None;
    let mut duration: Option<String> = None;

    for run in runs {
        let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
        if text.is_empty() || text == "•" || text == "&" || text == "," {
            continue;
        }
        if parse_duration_secs(text).is_some() {
            duration = Some(text.to_string());
            continue;
        }
        if let Some(browse_id) = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
        {
            if browse_id.starts_with("UC") {
                artists.push(ArtistRef {
                    name: text.to_string(),
                    browse_id: Some(browse_id.to_string()),
                });
            } else if browse_id.starts_with("MPRE") || browse_id.starts_with("OLAK") {
                album = Some((text.to_string(), Some(browse_id.to_string())));
            }
        }
    }

    (artists, album, duration)
}

fn fallback_artist_names(subtitle: &str) -> Vec<ArtistRef> {
    let skip_words = [
        "song", "video", "album", "single", "ep", "playlist", "artist", "plays", "views",
        "listeners",
    ];
    let mut out = Vec::new();
    for segment in subtitle.split('•').map(str::trim) {
        if segment.is_empty() || parse_duration_secs(segment).is_some() {
            continue;
        }
        let low = segment.to_lowercase();
        if skip_words.iter().any(|w| low == *w || low.ends_with(w)) {
            continue;
        }
        if segment.chars().all(|c| c.is_ascii_digit()) && segment.len() == 4 {
            continue;
        }
        out.push(ArtistRef {
            name: segment.to_string(),
            browse_id: None,
        });
        break;
    }
    out
}

pub fn parse_two_row_item(renderer: &Value, is_video_shelf: bool) -> Option<ShelfItem> {
    let title = runs_text(renderer.get("title"));
    if title.is_empty() {
        return None;
    }
    let subtitle = runs_text(renderer.get("subtitle"));
    let thumbnail_url = best_thumbnail(renderer.get("thumbnailRenderer"), 544);

    let nav = renderer.get("navigationEndpoint");
    let watch = nav
        .and_then(|n| n.get("watchEndpoint"))
        .or_else(|| {
            renderer.pointer(
                "/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint",
            )
        });
    let watch_playlist = nav
        .and_then(|n| n.get("watchPlaylistEndpoint"))
        .or_else(|| {
            renderer.pointer(
                "/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint",
            )
        });
    let browse = nav.and_then(|n| n.get("browseEndpoint"));

    let video_id = watch
        .and_then(|w| w.get("videoId"))
        .and_then(Value::as_str)
        .map(String::from);
    let browse_id = browse
        .and_then(|b| b.get("browseId"))
        .and_then(Value::as_str)
        .map(String::from);
    let playlist_id = watch_playlist
        .and_then(|w| w.get("playlistId"))
        .or_else(|| watch.and_then(|w| w.get("playlistId")))
        .and_then(Value::as_str)
        .map(String::from);
    let params = browse
        .and_then(|b| b.get("params"))
        .and_then(Value::as_str)
        .map(String::from);

    let subtitle_runs = renderer
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (mut artists, _, duration_text) = extract_artists_and_album(&subtitle_runs);
    if artists.is_empty() {
        artists = fallback_artist_names(&subtitle);
    }

    let kind = if let Some(ref bid) = browse_id {
        classify_browse_id(bid, &subtitle)
    } else if video_id.is_some() {
        let video_type = watch
            .and_then(|w| {
                w.pointer("/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
            })
            .and_then(Value::as_str)
            .unwrap_or("");
        if is_video_shelf || video_type == "MUSIC_VIDEO_TYPE_OMV" || video_type == "MUSIC_VIDEO_TYPE_UGC" {
            BrowseItemKind::Video
        } else {
            BrowseItemKind::Song
        }
    } else if playlist_id.is_some() {
        BrowseItemKind::Radio
    } else {
        return None;
    };

    Some(ShelfItem {
        kind,
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        playlist_id,
        params,
        duration_secs: duration_text.as_deref().and_then(parse_duration_secs),
        duration_text,
        artists,
        is_explicit: has_explicit_badge(renderer),
        accent_color: None,
    })
}

pub fn parse_responsive_list_item(renderer: &Value) -> Option<ShelfItem> {
    let flex_cols = renderer.get("flexColumns").and_then(Value::as_array)?;
    let first_col = flex_cols
        .first()?
        .get("musicResponsiveListItemFlexColumnRenderer")?;
    let title = runs_text(first_col.get("text"));
    if title.is_empty() {
        return None;
    }

    let mut subtitle_parts = Vec::new();
    let mut all_subtitle_runs = Vec::new();
    for col in flex_cols.iter().skip(1) {
        if let Some(text_obj) = col
            .get("musicResponsiveListItemFlexColumnRenderer")
            .and_then(|c| c.get("text"))
        {
            let t = runs_text(Some(text_obj));
            if !t.is_empty() {
                subtitle_parts.push(t);
            }
            if let Some(runs) = text_obj.get("runs").and_then(Value::as_array) {
                all_subtitle_runs.extend(runs.iter().cloned());
            }
        }
    }

    let mut fixed_duration: Option<String> = None;
    if let Some(fixed_cols) = renderer.get("fixedColumns").and_then(Value::as_array) {
        for col in fixed_cols {
            let t = runs_text(
                col.pointer("/musicResponsiveListItemFixedColumnRenderer/text"),
            );
            if parse_duration_secs(&t).is_some() {
                fixed_duration = Some(t);
                break;
            }
        }
    }

    let subtitle = subtitle_parts.join(" • ");
    let (mut artists, _, run_duration) = extract_artists_and_album(&all_subtitle_runs);
    if artists.is_empty() {
        artists = fallback_artist_names(&subtitle);
    }
    let duration_text = fixed_duration.or(run_duration);

    let title_nav = first_col.pointer("/text/runs/0/navigationEndpoint");
    let row_nav = renderer.get("navigationEndpoint");
    let overlay_nav = renderer.pointer(
        "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint",
    );

    let video_id = title_nav
        .and_then(|n| n.pointer("/watchEndpoint/videoId"))
        .or_else(|| overlay_nav.and_then(|n| n.pointer("/watchEndpoint/videoId")))
        .or_else(|| renderer.pointer("/playlistItemData/videoId"))
        .and_then(Value::as_str)
        .map(String::from);

    let browse_id = row_nav
        .and_then(|n| n.pointer("/browseEndpoint/browseId"))
        .or_else(|| title_nav.and_then(|n| n.pointer("/browseEndpoint/browseId")))
        .and_then(Value::as_str)
        .map(String::from);

    let playlist_id = title_nav
        .and_then(|n| n.pointer("/watchEndpoint/playlistId"))
        .or_else(|| overlay_nav.and_then(|n| n.pointer("/watchEndpoint/playlistId")))
        .or_else(|| overlay_nav.and_then(|n| n.pointer("/watchPlaylistEndpoint/playlistId")))
        .and_then(Value::as_str)
        .map(String::from);

    let kind = if video_id.is_some() {
        let low_sub = subtitle.to_lowercase();
        if low_sub.starts_with("video") {
            BrowseItemKind::Video
        } else {
            BrowseItemKind::Song
        }
    } else if let Some(ref bid) = browse_id {
        classify_browse_id(bid, &subtitle)
    } else {
        return None;
    };

    let thumbnail_url = best_thumbnail(renderer.get("thumbnail"), 544);

    Some(ShelfItem {
        kind,
        title,
        subtitle,
        thumbnail_url,
        video_id,
        browse_id,
        playlist_id,
        params: None,
        duration_secs: duration_text.as_deref().and_then(parse_duration_secs),
        duration_text,
        artists,
        is_explicit: has_explicit_badge(renderer),
        accent_color: None,
    })
}

fn parse_mood_button(renderer: &Value) -> Option<ShelfItem> {
    let title = runs_text(renderer.get("buttonText"));
    if title.is_empty() {
        return None;
    }
    let ep = renderer
        .pointer("/clickCommand/browseEndpoint")
        .or_else(|| renderer.pointer("/navigationEndpoint/browseEndpoint"))?;
    let browse_id = ep.get("browseId").and_then(Value::as_str)?.to_string();
    let params = ep.get("params").and_then(Value::as_str).map(String::from);
    let accent_color = renderer
        .pointer("/solid/leftStripeColor")
        .and_then(Value::as_u64)
        .map(|argb| format!("#{:06X}", argb & 0x00FF_FFFF));

    Some(ShelfItem {
        kind: BrowseItemKind::MoodGenre,
        title,
        subtitle: String::new(),
        thumbnail_url: None,
        video_id: None,
        browse_id: Some(browse_id),
        playlist_id: None,
        params,
        duration_secs: None,
        duration_text: None,
        artists: vec![],
        is_explicit: false,
        accent_color,
    })
}

fn parse_carousel_shelf(carousel: &Value) -> Option<HomeShelf> {
    let header = carousel
        .pointer("/header/musicCarouselShelfBasicHeaderRenderer")?;
    let title = runs_text(header.get("title"));
    if title.is_empty() {
        return None;
    }
    let strapline = {
        let s = runs_text(header.get("strapline"));
        if s.is_empty() { None } else { Some(s) }
    };
    let more_ep = header
        .pointer("/moreContentButton/buttonRenderer/navigationEndpoint/browseEndpoint")
        .or_else(|| header.pointer("/title/runs/0/navigationEndpoint/browseEndpoint"));
    let more_browse_id = more_ep
        .and_then(|e| e.get("browseId"))
        .and_then(Value::as_str)
        .map(String::from);
    let more_params = more_ep
        .and_then(|e| e.get("params"))
        .and_then(Value::as_str)
        .map(String::from);

    let contents = carousel.get("contents").and_then(Value::as_array)?;
    let is_video_shelf = title.to_lowercase().contains("video");

    let mut items = Vec::new();
    let mut list_count = 0usize;
    let mut mood_count = 0usize;

    for entry in contents {
        if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
            if let Some(item) = parse_two_row_item(two_row, is_video_shelf) {
                items.push(item);
            }
        } else if let Some(list_item) = entry.get("musicResponsiveListItemRenderer") {
            if let Some(item) = parse_responsive_list_item(list_item) {
                list_count += 1;
                items.push(item);
            }
        } else if let Some(mood) = entry.get("musicNavigationButtonRenderer") {
            if let Some(item) = parse_mood_button(mood) {
                mood_count += 1;
                items.push(item);
            }
        }
    }

    if items.is_empty() {
        return None;
    }

    let layout = if mood_count > 0 && mood_count == items.len() {
        ShelfLayout::MoodGrid
    } else if list_count > 0 && list_count == items.len() {
        ShelfLayout::QuickPicksList
    } else if is_video_shelf {
        ShelfLayout::VideoCarousel
    } else {
        ShelfLayout::Carousel
    };

    Some(HomeShelf {
        title,
        strapline,
        layout,
        items,
        more_browse_id,
        more_params,
    })
}

fn parse_plain_shelf(shelf: &Value) -> Option<HomeShelf> {
    let title = runs_text(shelf.get("title"));
    let contents = shelf.get("contents").and_then(Value::as_array)?;
    let items: Vec<ShelfItem> = contents
        .iter()
        .filter_map(|entry| {
            entry
                .get("musicResponsiveListItemRenderer")
                .and_then(parse_responsive_list_item)
                .or_else(|| {
                    entry
                        .get("musicTwoRowItemRenderer")
                        .and_then(|r| parse_two_row_item(r, false))
                })
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(HomeShelf {
        title: if title.is_empty() {
            "Featured".to_string()
        } else {
            title
        },
        strapline: None,
        layout: ShelfLayout::QuickPicksList,
        items,
        more_browse_id: None,
        more_params: None,
    })
}

fn parse_grid_shelf(grid: &Value) -> Option<HomeShelf> {
    let title = runs_text(grid.pointer("/header/gridHeaderRenderer/title"));
    let raw_items = grid.get("items").and_then(Value::as_array)?;
    let mut items = Vec::new();
    let mut mood_count = 0usize;
    for entry in raw_items {
        if let Some(mood) = entry.get("musicNavigationButtonRenderer") {
            if let Some(item) = parse_mood_button(mood) {
                mood_count += 1;
                items.push(item);
            }
        } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
            if let Some(item) = parse_two_row_item(two_row, false) {
                items.push(item);
            }
        }
    }
    if items.is_empty() {
        return None;
    }
    Some(HomeShelf {
        title: if title.is_empty() {
            "Moods & Genres".to_string()
        } else {
            title
        },
        strapline: None,
        layout: if mood_count == items.len() {
            ShelfLayout::MoodGrid
        } else {
            ShelfLayout::Carousel
        },
        items,
        more_browse_id: None,
        more_params: None,
    })
}

pub fn parse_home(raw: &Value) -> HomePageData {
    let section_list = raw.pointer(
        "/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer",
    );
    let mut shelves = Vec::new();

    if let Some(contents) = section_list
        .and_then(|s| s.get("contents"))
        .and_then(Value::as_array)
    {
        for section in contents {
            if let Some(c) = section.get("musicCarouselShelfRenderer") {
                if let Some(shelf) = parse_carousel_shelf(c) {
                    shelves.push(shelf);
                }
            } else if let Some(s) = section.get("musicShelfRenderer") {
                if let Some(shelf) = parse_plain_shelf(s) {
                    shelves.push(shelf);
                }
            } else if let Some(g) = section.get("gridRenderer") {
                if let Some(shelf) = parse_grid_shelf(g) {
                    shelves.push(shelf);
                }
            }
        }
    }

    let continuation = section_list
        .and_then(|s| s.pointer("/continuations/0/nextContinuationData/continuation"))
        .and_then(Value::as_str)
        .map(String::from);

    HomePageData {
        shelves,
        continuation,
    }
}

pub fn parse_search(query: &str, raw: &Value) -> SearchResultData {
    let mut top_result: Option<ShelfItem> = None;
    let mut sections: Vec<SearchSection> = Vec::new();

    let mut cards = Vec::new();
    collect_renderers(raw, "musicCardShelfRenderer", &mut cards);
    if let Some(card) = cards.first() {
        let title = runs_text(card.get("title"));
        let subtitle = runs_text(card.get("subtitle"));
        let thumbnail_url = best_thumbnail(card.get("thumbnail"), 544);
        let nav = card.pointer("/title/runs/0/navigationEndpoint");
        let video_id = nav
            .and_then(|n| n.pointer("/watchEndpoint/videoId"))
            .and_then(Value::as_str)
            .map(String::from);
        let browse_id = nav
            .and_then(|n| n.pointer("/browseEndpoint/browseId"))
            .and_then(Value::as_str)
            .map(String::from);
        let playlist_id = nav
            .and_then(|n| n.pointer("/watchEndpoint/playlistId"))
            .or_else(|| card.pointer("/buttons/0/buttonRenderer/command/watchPlaylistEndpoint/playlistId"))
            .and_then(Value::as_str)
            .map(String::from);
        let subtitle_runs = card
            .pointer("/subtitle/runs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let (mut artists, _, duration_text) = extract_artists_and_album(&subtitle_runs);
        if artists.is_empty() {
            artists = fallback_artist_names(&subtitle);
        }
        let kind = if video_id.is_some() {
            BrowseItemKind::Song
        } else if let Some(ref bid) = browse_id {
            classify_browse_id(bid, &subtitle)
        } else {
            BrowseItemKind::Song
        };

        if !title.is_empty() {
            top_result = Some(ShelfItem {
                kind,
                title,
                subtitle,
                thumbnail_url,
                video_id,
                browse_id,
                playlist_id,
                params: None,
                duration_secs: duration_text.as_deref().and_then(parse_duration_secs),
                duration_text,
                artists,
                is_explicit: has_explicit_badge(card),
                accent_color: None,
            });
        }
    }

    let mut shelves = Vec::new();
    collect_renderers(raw, "musicShelfRenderer", &mut shelves);
    for shelf in shelves {
        let title = runs_text(shelf.get("title"));
        let Some(contents) = shelf.get("contents").and_then(Value::as_array) else {
            continue;
        };
        let items: Vec<ShelfItem> = contents
            .iter()
            .filter_map(|c| {
                c.get("musicResponsiveListItemRenderer")
                    .and_then(parse_responsive_list_item)
            })
            .collect();
        if !items.is_empty() {
            sections.push(SearchSection {
                title: if title.is_empty() {
                    "Results".to_string()
                } else {
                    title
                },
                items,
            });
        }
    }

    SearchResultData {
        query: query.to_string(),
        top_result,
        sections,
    }
}

pub fn parse_search_suggestions(raw: &Value) -> SearchSuggestionsData {
    let mut queries = Vec::new();
    let mut sug_renderers = Vec::new();
    collect_renderers(raw, "searchSuggestionRenderer", &mut sug_renderers);
    for r in sug_renderers {
        let text = runs_text(r.get("suggestion"));
        if !text.is_empty() && !queries.contains(&text) {
            queries.push(text);
        }
    }

    let mut direct_items = Vec::new();
    let mut row_renderers = Vec::new();
    collect_renderers(raw, "musicResponsiveListItemRenderer", &mut row_renderers);
    for r in row_renderers {
        if let Some(item) = parse_responsive_list_item(r) {
            direct_items.push(item);
        }
    }

    SearchSuggestionsData {
        queries,
        direct_items,
    }
}

pub fn parse_collection(browse_id: &str, raw: &Value) -> Option<CollectionPageData> {
    let mut headers = Vec::new();
    collect_renderers(raw, "musicResponsiveHeaderRenderer", &mut headers);
    if headers.is_empty() {
        collect_renderers(raw, "musicDetailHeaderRenderer", &mut headers);
    }
    let header = headers.first().copied();

    let title = header
        .map(|h| runs_text(h.get("title")))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Collection".to_string());
    let subtitle = header
        .map(|h| runs_text(h.get("subtitle")))
        .unwrap_or_default();
    let second_subtitle = header
        .map(|h| runs_text(h.get("secondSubtitle")))
        .filter(|s| !s.is_empty());
    let description = header
        .map(|h| {
            runs_text(
                h.pointer("/description/musicDescriptionShelfRenderer/description")
                    .or_else(|| h.get("description")),
            )
        })
        .filter(|s| !s.is_empty());
    let thumbnail_url = header.and_then(|h| best_thumbnail(h.get("thumbnail"), 544));

    let strapline_runs = header
        .and_then(|h| {
            h.pointer("/straplineTextOne/runs")
                .or_else(|| h.pointer("/subtitle/runs"))
        })
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (mut artists, _, _) = extract_artists_and_album(&strapline_runs);
    if artists.is_empty() {
        let strap_text = header
            .map(|h| runs_text(h.get("straplineTextOne")))
            .unwrap_or_default();
        if !strap_text.is_empty() {
            artists.push(ArtistRef {
                name: strap_text,
                browse_id: None,
            });
        }
    }

    let mut rows = Vec::new();
    collect_renderers(raw, "musicResponsiveListItemRenderer", &mut rows);

    let mut tracks = Vec::new();
    let album_name = if browse_id.starts_with("MPRE") || browse_id.starts_with("OLAK") {
        Some(title.clone())
    } else {
        None
    };

    for row in rows {
        let Some(item) = parse_responsive_list_item(row) else {
            continue;
        };
        let Some(mut song) = item.to_song() else {
            continue;
        };
        if song.artists.is_empty() && !artists.is_empty() {
            song.artists = artists.clone();
            song.artist_text = artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
        }
        if song.thumbnail_url.is_none() {
            song.thumbnail_url = thumbnail_url.clone();
        }
        if song.album_name.is_none() {
            song.album_name = album_name.clone();
            if album_name.is_some() {
                song.album_browse_id = Some(browse_id.to_string());
            }
        }
        tracks.push(song);
    }

    let playlist_id = raw
        .pointer("/microformat/microformatDataRenderer/urlCanonical")
        .and_then(Value::as_str)
        .and_then(|u| u.split("list=").nth(1))
        .map(|s| s.split('&').next().unwrap_or(s).to_string())
        .or_else(|| {
            browse_id
                .strip_prefix("VL")
                .map(String::from)
        });

    Some(CollectionPageData {
        browse_id: browse_id.to_string(),
        playlist_id,
        kind: classify_browse_id(browse_id, &subtitle),
        title,
        subtitle,
        second_subtitle,
        description,
        thumbnail_url,
        artists,
        tracks,
    })
}

pub fn parse_artist(browse_id: &str, raw: &Value) -> Option<ArtistPageData> {
    let header = raw
        .pointer("/header/musicImmersiveHeaderRenderer")
        .or_else(|| raw.pointer("/header/musicVisualHeaderRenderer"))?;

    let name = runs_text(header.get("title"));
    if name.is_empty() {
        return None;
    }
    let description = {
        let d = runs_text(header.get("description"));
        if d.is_empty() { None } else { Some(d) }
    };
    let subscribers = {
        let s = runs_text(
            header.pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountText"),
        );
        if s.is_empty() { None } else { Some(s) }
    };
    let thumbnail_url = best_thumbnail(header.get("thumbnail"), 544);
    let banner_url = best_thumbnail(header.get("thumbnail"), 1440);

    let shuffle_playlist_id = header
        .pointer("/playButton/buttonRenderer/navigationEndpoint/watchEndpoint/playlistId")
        .and_then(Value::as_str)
        .map(String::from);
    let radio_playlist_id = header
        .pointer("/startRadioButton/buttonRenderer/navigationEndpoint/watchEndpoint/playlistId")
        .and_then(Value::as_str)
        .map(String::from);

    let mut top_songs = Vec::new();
    let mut shelves = Vec::new();

    if let Some(contents) = raw
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for section in contents {
            if let Some(shelf) = section.get("musicShelfRenderer") {
                if let Some(items) = shelf.get("contents").and_then(Value::as_array) {
                    for row in items {
                        if let Some(mut song) = row
                            .get("musicResponsiveListItemRenderer")
                            .and_then(parse_responsive_list_item)
                            .and_then(|i| i.to_song())
                        {
                            if song.artists.is_empty() {
                                song.artists = vec![ArtistRef {
                                    name: name.clone(),
                                    browse_id: Some(browse_id.to_string()),
                                }];
                                song.artist_text = name.clone();
                            }
                            top_songs.push(song);
                        }
                    }
                }
            } else if let Some(carousel) = section.get("musicCarouselShelfRenderer") {
                if let Some(s) = parse_carousel_shelf(carousel) {
                    shelves.push(s);
                }
            }
        }
    }

    Some(ArtistPageData {
        browse_id: browse_id.to_string(),
        name,
        description,
        subscribers,
        thumbnail_url,
        banner_url,
        shuffle_playlist_id,
        radio_playlist_id,
        top_songs,
        shelves,
    })
}

pub fn parse_watch_next(raw: &Value) -> Vec<Song> {
    let mut renderers = Vec::new();
    collect_renderers(raw, "playlistPanelVideoRenderer", &mut renderers);
    let mut songs = Vec::new();
    for r in renderers {
        let Some(video_id) = r.get("videoId").and_then(Value::as_str) else {
            continue;
        };
        let title = runs_text(r.get("title"));
        if title.is_empty() {
            continue;
        }
        let byline_runs = r
            .pointer("/longBylineText/runs")
            .or_else(|| r.pointer("/shortBylineText/runs"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let (mut artists, album, _) = extract_artists_and_album(&byline_runs);
        let subtitle = runs_text(r.get("shortBylineText"));
        if artists.is_empty() {
            artists = fallback_artist_names(&subtitle);
        }
        let duration_text = {
            let t = runs_text(r.get("lengthText"));
            if t.is_empty() { None } else { Some(t) }
        };
        let duration_secs = duration_text.as_deref().and_then(parse_duration_secs);
        let thumbnail_url = best_thumbnail(r.get("thumbnail"), 544);
        let artist_text = if artists.is_empty() {
            subtitle
        } else {
            artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };

        songs.push(Song {
            video_id: video_id.to_string(),
            title,
            artists,
            artist_text,
            album_name: album.as_ref().map(|(n, _)| n.clone()),
            album_browse_id: album.and_then(|(_, id)| id),
            duration_secs,
            duration_text,
            thumbnail_url,
            is_explicit: has_explicit_badge(r),
            is_video: false,
        });
    }
    songs
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_duration_strings() {
        assert_eq!(parse_duration_secs("3:45"), Some(225));
        assert_eq!(parse_duration_secs("1:02:03"), Some(3723));
        assert_eq!(parse_duration_secs("invalid"), None);
    }

    #[test]
    fn parses_home_carousel_and_quick_picks() {
        let fixture = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": {
                                                "musicCarouselShelfBasicHeaderRenderer": {
                                                    "title": { "runs": [{ "text": "Quick picks" }] }
                                                }
                                            },
                                            "contents": [{
                                                "musicResponsiveListItemRenderer": {
                                                    "flexColumns": [
                                                        {
                                                            "musicResponsiveListItemFlexColumnRenderer": {
                                                                "text": {
                                                                    "runs": [{
                                                                        "text": "Starboy",
                                                                        "navigationEndpoint": {
                                                                            "watchEndpoint": { "videoId": "34Na4j8AVgA" }
                                                                        }
                                                                    }]
                                                                }
                                                            }
                                                        },
                                                        {
                                                            "musicResponsiveListItemFlexColumnRenderer": {
                                                                "text": {
                                                                    "runs": [{
                                                                        "text": "The Weeknd",
                                                                        "navigationEndpoint": {
                                                                            "browseEndpoint": { "browseId": "UC0WP5P-ufpRfjbNrmOWwLBQ" }
                                                                        }
                                                                    }]
                                                                }
                                                            }
                                                        }
                                                    ],
                                                    "fixedColumns": [{
                                                        "musicResponsiveListItemFixedColumnRenderer": {
                                                            "text": { "runs": [{ "text": "3:50" }] }
                                                        }
                                                    }]
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let parsed = parse_home(&fixture);
        assert_eq!(parsed.shelves.len(), 1);
        assert_eq!(parsed.shelves[0].title, "Quick picks");
        assert_eq!(parsed.shelves[0].layout, ShelfLayout::QuickPicksList);
        let item = &parsed.shelves[0].items[0];
        assert_eq!(item.title, "Starboy");
        assert_eq!(item.video_id.as_deref(), Some("34Na4j8AVgA"));
        assert_eq!(item.duration_secs, Some(230));
        assert_eq!(item.artists[0].name, "The Weeknd");
    }
}
