use super::*;
use copied_clipboard::Revision;
use copied_core::{FormatProfile, MarkdownConversion};
use copied_engine::CopyOutcome;

pub(crate) const ACTIONS: &[(&str, &str)] = &[
    #[cfg(target_os = "macos")]
    ("smart-paste", "KeyV"),
    #[cfg(target_os = "macos")]
    ("selection", "KeyS"),
    ("retry", "KeyR"),
    ("copy-as-markdown", "KeyM"),
    ("next-part", "KeyN"),
];

pub(crate) struct Queue {
    parts: Vec<MarkdownConversion>,
    index: usize,
    revision: Revision,
}

impl<F: WindowFactory> Desktop<F> {
    pub(crate) fn install_actions(&mut self, app: &tauri::AppHandle) {
        if self.capabilities.global_shortcuts != ShortcutCapability::Direct {
            return;
        }
        self.action_app = Some(app.clone());
        if self.engine.config.tools.shortcuts
            && let Err(error) = self.toggle_actions(true)
        {
            self.engine.config.tools.shortcuts = false;
            self.engine
                .notifier
                .warn("Paste shortcuts unavailable", &error.to_string());
        }
    }

    fn prepare_actions(&mut self) {
        let Some(app) = &self.action_app else {
            return;
        };
        for &(action, key) in ACTIONS {
            let handle = app.clone();
            let backend = DesktopShortcut::new(ShortcutCapability::Direct, move || {
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    let result = crate::with_desktop(&app, |desktop| desktop.action(action));
                    crate::tray::present_operation_error(&app, result);
                });
            });
            self.actions.push((
                ShortcutSpec {
                    code: key.into(),
                    ..copied_config::default_shortcut()
                },
                backend,
            ));
        }
    }

    pub(super) fn toggle_actions(&mut self, enable: bool) -> Result<(), DesktopError> {
        if enable {
            self.require_direct_shortcut()?;
            if self.actions.is_empty() {
                self.prepare_actions();
            }
            for (spec, backend) in &mut self.actions {
                if let Err(error) = backend.bind(spec) {
                    for (_, backend) in &mut self.actions {
                        backend.unbind();
                    }
                    return Err(error.into());
                }
            }
        } else {
            for (_, backend) in &mut self.actions {
                backend.unbind();
            }
            if self.action_app.is_some() {
                self.actions.clear();
            }
        }
        Ok(())
    }

    pub(crate) fn action(&mut self, action: &str) -> Result<(), DesktopError> {
        if self.shortcut.is_recording() || self.engine.picker.panel.is_some() {
            return Ok(());
        }
        self.focused_app = frontmost(&self.active_app);
        match action {
            "retry" => {
                let original = self
                    .engine
                    .last_source()
                    .ok_or(DesktopError::Action("Copy with copied.md first."))?
                    .markdown
                    .clone();
                self.pick_source(original)
            }
            "copy-as-markdown" => self.copy_html_as_markdown(),
            "next-part" => self.next_part(),
            #[cfg(target_os = "macos")]
            "selection" => {
                let text = crate::accessibility::Focus::capture()
                    .and_then(|focus| focus.selection())
                    .map_err(DesktopError::Action)?;
                self.pick_source(text)
            }
            #[cfg(target_os = "macos")]
            "smart-paste" => {
                let focus = crate::accessibility::Focus::capture();
                if self.focused_app.is_none() || self.focused_app != frontmost(&self.active_app) {
                    return Err(DesktopError::Action(
                        "Select a destination field before using Smart Paste.",
                    ));
                }
                let previous = self.engine.config.last_target;
                let outcome = self.engine.start_copy(
                    ShortcutCopyMode::CopyOnly,
                    self.focused_app.as_ref().map(|a| a.id.as_str()),
                )?;
                self.remember_copy(previous);
                let CopyOutcome::Copied(summary) = outcome else {
                    return Ok(());
                };
                if summary.warning.is_some() {
                    return Ok(());
                }
                let recent = self.engine.last_source().ok_or(DesktopError::Unavailable)?;
                let result = focus.and_then(|focus| {
                    focus.paste(|| self.engine.board.revision() == Ok(recent.written_revision))
                });
                self.engine
                    .notifier
                    .0
                    .retain(|event| !matches!(event, Feedback::Copied(_)));
                match result {
                    Ok(()) => self.engine.notifier.0.push(Feedback::Success(
                        format!("Pasted as {}", summary.label),
                        "".into(),
                    )),
                    Err(detail) => self
                        .engine
                        .notifier
                        .warn("Converted for manual paste", detail),
                }
                Ok(())
            }
            _ => Err(DesktopError::Unavailable),
        }
    }

    fn pick_source(&mut self, source: String) -> Result<(), DesktopError> {
        let outcome = self
            .engine
            .start_from_markdown(source, self.focused_app.as_ref().map(|a| a.id.as_str()))?;
        if let CopyOutcome::PickerOpened(id) = outcome
            && let Some(error) = self.engine.picker.failure.take()
        {
            self.engine.handle_picker_dismiss(id)?;
            return Err(error.into());
        }
        Ok(())
    }

    pub(crate) fn recent_source(&mut self, id: u64) -> Result<(), DesktopError> {
        let source = self
            .engine
            .recent()
            .find(|(key, _)| *key == id)
            .map(|(_, s)| s.to_owned())
            .ok_or(DesktopError::Action("This item has expired."))?;
        if let Some(op) = self.engine.active.as_ref().map(|s| s.op_id) {
            self.dismiss_for_replacement(op)?;
        }
        let opened = self.pick_source(source);
        if opened.is_err() {
            self.engine.picker.hide();
        }
        opened
    }

    pub(crate) fn prepared(
        &mut self,
        id: OpId,
        profile: FormatProfile,
    ) -> Result<std::sync::Arc<copied_core::PreparedMarkdown>, DesktopError> {
        Ok(self.engine.prepared(id, profile)?)
    }

    pub(crate) fn copy_parts(
        &mut self,
        id: OpId,
        parts: Vec<MarkdownConversion>,
        index: usize,
    ) -> Result<(), DesktopError> {
        let session = self
            .engine
            .active
            .as_ref()
            .filter(|s| s.op_id == id)
            .ok_or(EngineError::StaleOpId)?;
        let part = parts.get(index).ok_or(DesktopError::Unavailable)?;
        let original = session.original_markdown.clone();
        let revision = self
            .engine
            .write_part(&original, part, session.expected_revision)?;
        self.dismiss(id)?;
        self.advance(parts, index, revision);
        Ok(())
    }

    fn advance(&mut self, parts: Vec<MarkdownConversion>, index: usize, revision: Revision) {
        let index = index + 1;
        let more = index < parts.len();
        let title = format!("Copied part {index} of {}", parts.len());
        if let Some(warning) = parts[index - 1]
            .diagnostics
            .iter()
            .find(|d| d.severity == DiagnosticSeverity::Warning)
        {
            self.engine.notifier.warn(&title, &warning.message);
        } else {
            let detail = if more {
                "Paste, then choose Copy Next Part from the tray."
            } else {
                "Last part ready to paste."
            };
            self.engine
                .notifier
                .0
                .push(Feedback::Success(title, detail.into()));
        }
        self.queue = more.then_some(Queue {
            parts,
            index,
            revision,
        });
    }

    pub(crate) fn expire_queue(&mut self) {
        if self.engine.active.is_none() {
            self.split_preview = None;
        }
        if let Some(queue) = &self.queue
            && self
                .engine
                .last_source()
                .is_none_or(|r| r.written_revision != queue.revision)
        {
            self.queue = None;
        }
    }

    pub(crate) fn next_label(&self) -> Option<String> {
        self.queue
            .as_ref()
            .map(|q| format!("Copy Next Part ({} of {})", q.index + 1, q.parts.len()))
    }

    fn next_part(&mut self) -> Result<(), DesktopError> {
        let Queue {
            parts,
            index,
            revision,
        } = self
            .queue
            .take()
            .ok_or(DesktopError::Action("Split a message in the picker first."))?;
        let original = self
            .engine
            .last_source()
            .ok_or(DesktopError::Unavailable)?
            .markdown
            .clone();
        let revision = self.engine.write_part(&original, &parts[index], revision)?;
        self.advance(parts, index, revision);
        Ok(())
    }
}
