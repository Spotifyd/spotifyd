use librespot_metadata::audio::UniqueFields;

/// Derives the (artist, album) pair shown in Now Playing from a track's
/// unique fields. Kept separate from `handle_event` so it can be unit
/// tested without needing a live `AudioItem`.
pub(crate) fn artist_and_album(unique_fields: &UniqueFields) -> (Option<String>, Option<String>) {
    match unique_fields {
        UniqueFields::Track { artists, album, .. } => (
            Some(
                artists
                    .iter()
                    .map(|a| a.name.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            Some(album.clone()),
        ),
        UniqueFields::Local { artists, album, .. } => (artists.clone(), album.clone()),
        UniqueFields::Episode { show_name, .. } => (Some(show_name.clone()), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use librespot_core::{SpotifyId, SpotifyUri, date::Date};
    use librespot_metadata::artist::{ArtistRole, ArtistWithRole, ArtistsWithRole};
    use std::path::PathBuf;

    fn fake_artist(name: &str) -> ArtistWithRole {
        ArtistWithRole {
            id: SpotifyUri::Artist {
                id: SpotifyId { id: 0 },
            },
            name: name.to_string(),
            role: ArtistRole::ARTIST_ROLE_MAIN_ARTIST,
        }
    }

    #[test]
    fn artist_and_album_from_track_joins_multiple_artists() {
        let fields = UniqueFields::Track {
            artists: ArtistsWithRole(vec![fake_artist("Boygenius"), fake_artist("Phoebe Bridgers")]),
            album: "the record".to_string(),
            album_artists: vec!["Boygenius".to_string()],
            popularity: 80,
            number: 1,
            disc_number: 1,
        };

        let (artist, album) = artist_and_album(&fields);

        assert_eq!(artist.as_deref(), Some("Boygenius, Phoebe Bridgers"));
        assert_eq!(album.as_deref(), Some("the record"));
    }

    #[test]
    fn artist_and_album_from_local_file_passes_through_optional_fields() {
        let fields = UniqueFields::Local {
            artists: Some("Local Artist".to_string()),
            album: None,
            album_artists: None,
            number: None,
            disc_number: None,
            path: PathBuf::from("/music/track.mp3"),
        };

        let (artist, album) = artist_and_album(&fields);

        assert_eq!(artist.as_deref(), Some("Local Artist"));
        assert_eq!(album, None);
    }

    #[test]
    fn artist_and_album_from_episode_uses_show_name_and_no_album() {
        let fields = UniqueFields::Episode {
            description: "an episode".to_string(),
            publish_time: Date::from_timestamp_ms(0).unwrap(),
            show_name: "My Podcast".to_string(),
        };

        let (artist, album) = artist_and_album(&fields);

        assert_eq!(artist.as_deref(), Some("My Podcast"));
        assert_eq!(album, None);
    }
}
