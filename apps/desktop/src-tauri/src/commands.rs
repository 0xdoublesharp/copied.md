use copied_config::{ConfigPatch, ConfigV2, ShortcutSpec};
use copied_core::{
    ConversionOptions, CopyTarget, FormatProfile, MarkdownConversion, convert_markdown,
};
use copied_engine::OpId;
use copied_platform::LoginItemStatus;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use crate::{
    DesktopError,
    desktop::{Desktop, DesktopState},
    with_desktop,
};

async fn on_main<T: Send + 'static>(
    app: AppHandle,
    action: impl FnOnce(&mut Desktop) -> Result<T, DesktopError> + Send + 'static,
) -> Result<T, String> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let dispatcher = app.clone();
    dispatcher
        .run_on_main_thread(move || {
            let result = with_desktop(&app, action).map_err(|error| error.to_string());
            let _ = sender.try_send(result);
        })
        .map_err(|error| error.to_string())?;
    receiver
        .recv()
        .await
        .ok_or_else(|| "The desktop application is closing.".to_string())?
}

#[tauri::command]
pub(crate) async fn get_desktop_state(app: AppHandle) -> Result<DesktopState, String> {
    on_main(app, |desktop| Ok(desktop.state())).await
}

#[tauri::command]
pub(crate) async fn picker_choose(
    app: AppHandle,
    op_id: u64,
    target: Option<CopyTarget>,
    profile: Option<FormatProfile>,
) -> Result<(), String> {
    on_main(app, move |desktop| match profile {
        Some(style) => desktop.choose_profile(OpId(op_id), target, style),
        None => desktop.choose(OpId(op_id), target),
    })
    .await
}

#[tauri::command]
pub(crate) async fn picker_dismiss(app: AppHandle, op_id: u64) -> Result<(), String> {
    on_main(app, move |desktop| desktop.dismiss(OpId(op_id))).await
}

#[tauri::command]
pub(crate) async fn copy_sample_markdown(
    app: AppHandle,
    markdown: String,
    target: CopyTarget,
) -> Result<(), String> {
    on_main(app, move |desktop| desktop.copy_sample(&markdown, target)).await
}

#[tauri::command]
pub(crate) async fn close_panel(app: AppHandle) -> Result<(), String> {
    on_main(app, |desktop| {
        if desktop.engine.picker.request.is_none() {
            desktop.close_panel()?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_config(app: AppHandle, patch: ConfigPatch) -> Result<ConfigV2, String> {
    on_main(app, move |desktop| desktop.update_config(patch)).await
}

#[tauri::command]
pub(crate) async fn set_app_pin(
    app: AppHandle,
    app_id: String,
    target: Option<CopyTarget>,
) -> Result<ConfigV2, String> {
    on_main(app, move |desktop| desktop.set_pin(app_id, target)).await
}

#[tauri::command]
pub(crate) async fn begin_shortcut_recording(app: AppHandle) -> Result<(), String> {
    on_main(app, Desktop::begin_recording).await
}

#[tauri::command]
pub(crate) async fn commit_shortcut_recording(
    app: AppHandle,
    spec: ShortcutSpec,
) -> Result<ConfigV2, String> {
    on_main(app, move |desktop| desktop.commit_recording(spec)).await
}

#[tauri::command]
pub(crate) async fn cancel_shortcut_recording(app: AppHandle) -> Result<(), String> {
    on_main(app, Desktop::cancel_recording).await
}

#[tauri::command]
pub(crate) async fn reset_shortcut(app: AppHandle) -> Result<ConfigV2, String> {
    on_main(app, Desktop::reset_shortcut).await
}

#[tauri::command]
pub(crate) async fn toggle_shortcut(app: AppHandle, enabled: bool) -> Result<ConfigV2, String> {
    on_main(app, move |desktop| desktop.toggle_shortcut(enabled)).await
}

#[tauri::command]
pub(crate) async fn toggle_login_item(
    app: AppHandle,
    enabled: bool,
) -> Result<LoginItemStatus, String> {
    on_main(app, move |desktop| desktop.toggle_login(enabled)).await
}

#[tauri::command]
pub(crate) fn preview_markdown(
    markdown: String,
    target: CopyTarget,
    source_url: Option<String>,
    decorative_unicode: bool,
) -> MarkdownConversion {
    convert_markdown(
        &markdown,
        target,
        &ConversionOptions {
            source_url,
            decorative_unicode,
        },
    )
}

// Keep source data and trusted clipboard payloads on the native side. The
// webview supplies a session and choices, never HTML to write to the board.
fn prepared(
    app: &AppHandle,
    op_id: u64,
    profile: FormatProfile,
) -> Result<std::sync::Arc<copied_core::PreparedMarkdown>, String> {
    let runtime = app.state::<crate::DesktopRuntime>();
    let mut desktop = runtime
        .desktop
        .lock()
        .map_err(|_| DesktopError::Unavailable.to_string())?;
    desktop
        .prepared(OpId(op_id), profile)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn preview_picker(
    app: AppHandle,
    op_id: u64,
    target: CopyTarget,
    profile: FormatProfile,
) -> Result<MarkdownConversion, String> {
    tauri::async_runtime::spawn_blocking(
        move || Ok(prepared(&app, op_id, profile)?.convert(target)),
    )
    .await
    .map_err(|e| e.to_string())?
}

// One complete split per open picker. Reuse the native representations when
// the user copies a previewed part. Late replies cannot write to another session.
#[derive(Clone)]
pub(crate) struct SplitPreview {
    key: (OpId, CopyTarget, FormatProfile, usize),
    parts: Arc<Vec<MarkdownConversion>>,
}

impl serde::Serialize for SplitPreview {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.parts.as_ref().serialize(serializer)
    }
}

#[tauri::command]
pub(crate) async fn split_picker(
    app: AppHandle,
    op_id: u64,
    target: CopyTarget,
    profile: FormatProfile,
    limit: usize,
) -> Result<SplitPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let key = (OpId(op_id), target, profile, limit);
        let runtime = app.state::<crate::DesktopRuntime>();
        let lock = || {
            runtime
                .desktop
                .lock()
                .map_err(|_| DesktopError::Unavailable.to_string())
        };
        let document = {
            let mut desktop = lock()?;
            if let Some(batch) = &desktop.split_preview
                && batch.key == key
            {
                return Ok(batch.clone());
            }
            desktop
                .prepared(key.0, profile)
                .map_err(|e| e.to_string())?
        };
        let parts = Arc::new(document.split(target, limit).map_err(|e| e.to_string())?);
        let mut desktop = lock()?;
        if desktop.engine.active.as_ref().map(|s| s.op_id) != Some(key.0) {
            return Err(copied_engine::EngineError::StaleOpId.to_string());
        }
        let preview = SplitPreview { key, parts };
        desktop.split_preview = Some(preview.clone());
        Ok(preview)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn copy_part(
    app: AppHandle,
    op_id: u64,
    target: CopyTarget,
    profile: FormatProfile,
    limit: usize,
    index: usize,
) -> Result<(), String> {
    let batch = split_picker(app.clone(), op_id, target, profile, limit).await?;
    on_main(app, move |desktop| {
        desktop.split_preview = None;
        desktop.copy_parts(OpId(op_id), Arc::unwrap_or_clone(batch.parts), index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn history(app: AppHandle, query: String) -> Result<Vec<(u64, String)>, String> {
    let query = query.to_lowercase();
    on_main(app, move |desktop| {
        Ok(desktop
            .engine
            .recent()
            .filter(|(_, text)| query.is_empty() || text.to_lowercase().contains(&query))
            .map(|(id, text)| {
                let snippet: String = text.chars().take(100).collect();
                let label = if snippet.contains("||")
                    || snippet.contains(">!")
                    || snippet.to_ascii_lowercase().contains("data-spoiler")
                {
                    "Message with a spoiler".into()
                } else {
                    snippet
                };
                (id, label)
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub(crate) async fn clear_history(app: AppHandle) -> Result<(), String> {
    on_main(app, |desktop| {
        desktop.engine.clear_history();
        desktop.queue = None;
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn use_history(app: AppHandle, id: u64) -> Result<(), String> {
    on_main(app, move |desktop| desktop.recent_source(id)).await
}
