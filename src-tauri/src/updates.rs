use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{Manager, ResourceId, Runtime, Webview};
use tauri_plugin_updater::UpdaterExt;

const CANARY_FEED: &str = "https://raw.githubusercontent.com/illkle/asom/canary/latest.json";

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Canary,
}

impl Channel {
    fn accepts(self, current: &Version, next: &Version) -> bool {
        let matches_channel = match self {
            Self::Stable => next.pre.is_empty(),
            Self::Canary => next.pre.starts_with("canary."),
        };
        // A channel switch can go backwards, but an ordinary update must advance.
        matches_channel && (current.pre.is_empty() != next.pre.is_empty() || next > current)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    rid: ResourceId,
    version: String,
    current_version: String,
    raw_json: serde_json::Value,
}

#[tauri::command]
pub async fn c_check_update<R: Runtime>(
    webview: Webview<R>,
    channel: Channel,
) -> Result<Option<AvailableUpdate>, String> {
    let mut builder = webview.updater_builder();
    if channel == Channel::Canary {
        builder = builder
            .endpoints(vec![CANARY_FEED.parse().expect("valid canary URL")])
            .map_err(|e| e.to_string())?;
    }
    let update = builder
        .version_comparator(move |current, remote| channel.accepts(&current, &remote.version))
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;

    // Keep the exact checked package for the updater plugin's downloadAndInstall.
    Ok(update.map(|update| AvailableUpdate {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        raw_json: update.raw_json.clone(),
        rid: webview.resources_table().add(update),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_allow_explicit_switches_but_not_rollbacks_within_a_channel() {
        let stable = Version::parse("0.2.14").unwrap();
        let older = Version::parse("0.2.13").unwrap();
        let canary = Version::parse("0.2.15-canary.9").unwrap();
        let newer = Version::parse("0.2.15-canary.10").unwrap();
        assert!(Channel::Stable.accepts(&canary, &stable));
        assert!(Channel::Canary.accepts(&stable, &canary));
        assert!(Channel::Stable.accepts(&older, &stable));
        assert!(Channel::Canary.accepts(&canary, &newer));
        assert!(!Channel::Stable.accepts(&stable, &older));
        assert!(!Channel::Canary.accepts(&newer, &canary));
        assert!(!Channel::Canary.accepts(&canary, &canary));
        assert!(!Channel::Stable.accepts(&stable, &stable));
        assert!(!Channel::Stable.accepts(&stable, &canary));
        assert!(!Channel::Canary.accepts(&older, &stable));
    }
}
