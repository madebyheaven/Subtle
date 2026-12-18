use super::*;
use crate::cleanup::Files;
use cpui::Ui;
use scheduler::Status;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Stdio,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const LEGACY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Subtle";
pub(super) struct Review {
    files: Files,
    shared: bool,
    legacy: bool,
    task: Option<Status>,
    task_path: String,
    exe: PathBuf,
    cache: PathBuf,
    result: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}
impl Review {
    pub(super) fn scan() -> Result<Self, String> {
        let exe = app_exe().to_owned();
        let cache = env::temp_dir().join("TranslucentTB");
        let mut files = Files::scan(&exe, &cache);
        let settings = env::current_exe().map_err(|e| e.to_string())?;
        files.add_settings(settings.clone());
        if ![&exe, &settings]
            .into_iter()
            .all(|path| files.items.iter().any(|i| &i.path == path && !i.shared))
        {
            return Err(
                "Cannot verify this executable. Check permissions and linked folders.".into(),
            );
        }
        let task = unsafe { scheduler::schedule(None) }.ok();
        let task_path = format!(
            "Task Scheduler — \\Subtle_{}",
            unsafe { scheduler::current_sid() }.unwrap_or_else(|_| "<user SID>".into())
        );
        Ok(Self {
            files,
            shared: false,
            legacy: unsafe { legacy_startup() },
            task,
            task_path,
            exe,
            cache,
            result: None,
        })
    }
    fn owns_task(&self) -> bool {
        matches!(self.task, Some(Status::Enabled | Status::Disabled))
    }
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, owner: Win) -> bool {
        let mut back = false;
        if let Some(rx) = &self.result {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    ui.close_window();
                    return false;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.column().fill().p(24).children(|ui| {
                        ui.heading("Preparing removal…");
                        ui.text("Checking the cleanup tool and startup entries.");
                    });
                    ui.request_repaint_after(std::time::Duration::from_millis(100));
                    return false;
                }
                result => {
                    let error = result
                        .ok()
                        .and_then(Result::err)
                        .unwrap_or_else(|| "Cleanup stopped.".to_owned());
                    unsafe {
                        warn(&error);
                    }
                    return true;
                }
            }
        }
        ui.column().fill().p(20).gap(12).children(|ui|{
            ui.title("Remove Subtle");
            ui.text("Subtle will exit and permanently delete the selected files. A report will show what was removed or kept.").w_fill();
            ui.scroll().fill().pr(12).gap(9).children(|ui|{
                self.details(ui);
            });
            ui.row().w_fill().children(|ui|{
                if ui.button("Cancel").outline().clicked(){back=true;}
                ui.spacer();
                if ui.button("Remove permanently").danger().clicked(){
                    let (tx,rx)=std::sync::mpsc::channel();
                    let plan=self.plan(owner);
                    let task=self.owns_task();
                    let legacy=self.legacy;
                    let window=owner as usize;
                    std::thread::spawn(move||{
                        let result=launch(plan,task,legacy);
                        if result.is_ok(){
                            unsafe{PostMessageW(window as Win,QUIT,0,0);}
                        }
                        let _=tx.send(result);
                    });
                    self.result=Some(rx);
                    ui.request_repaint();
                }
            });
        });
        back
    }
    fn details(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Startup");
        if self.owns_task() {
            ui.text(format!("Remove  ·  {}", self.task_path)).w_fill();
        } else if self.task.is_none() {
            ui.text(format!(
                "Unable to check {}. Check it manually after removal.",
                self.task_path
            ))
            .w_fill();
        } else if self.task == Some(Status::Other) {
            ui.text("Keeping a task for a different installation.")
                .w_fill();
        } else if !self.legacy {
            ui.text("No matching startup entry found.").muted();
        }
        if self.legacy {
            ui.text(format!("Remove  ·  {LEGACY}")).w_fill();
        }
        ui.heading("Files to delete");
        ui.text(self.exe.parent().unwrap().display().to_string())
            .w_fill();
        for item in self.files.items.iter().filter(|i| !i.shared) {
            ui.text(
                item.path
                    .strip_prefix(self.exe.parent().unwrap())
                    .unwrap_or(&item.path)
                    .display()
                    .to_string(),
            )
            .text_size(13)
            .muted()
            .w_fill();
        }
        if self.files.items.iter().any(|i| i.shared) {
            ui.heading("Older temporary files");
            ui.text("These may also belong to a separate TranslucentTB installation. Leave unchecked if you use one.").w_fill();
            ui.checkbox(&mut self.shared, "Also delete the shared files below");
            ui.text(self.cache.display().to_string()).w_fill();
            for i in self.files.items.iter().filter(|i| i.shared) {
                ui.text(i.path.file_name().unwrap().to_string_lossy())
                    .muted()
                    .w_fill();
            }
        }
        ui.heading("Folders to remove if empty");
        for (p, shared) in &self.files.dirs {
            if !shared || self.shared {
                ui.text(p.display().to_string()).muted().w_fill();
            }
        }
        ui.heading("Kept");
        ui.text(
            "Other files, downloaded ZIPs, Windows history and system frameworks stay in place.",
        )
        .w_fill();
        for s in &self.files.keep {
            ui.text(s).muted().w_fill();
        }
    }
    fn plan(&self, owner: Win) -> serde_json::Value {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(owner, &mut pid);
        }
        let mut notes = vec![];
        let mut record = |status: &str, kind: &str, path: &str, reason: &str| {
            notes
                .push(serde_json::json!({"status":status,"kind":kind,"path":path,"reason":reason}));
        };
        if self.owns_task() {
            record("Removed", "Startup", &self.task_path, "");
        } else if self.task.is_none() {
            record(
                "Review",
                "Startup",
                &self.task_path,
                "Could not verify this entry. Check Task Scheduler.",
            );
        } else if self.task == Some(Status::Other) {
            record(
                "Kept",
                "Startup",
                &self.task_path,
                "Belongs to another installation.",
            );
        }
        if self.legacy {
            record("Removed", "Startup", LEGACY, "");
        }
        for s in &self.files.keep {
            record("Kept", "Protected", s, "");
        }
        let mut files = vec![];
        for item in &self.files.items {
            if item.shared && !self.shared {
                record(
                    "Kept",
                    "Shared file",
                    &item.path.to_string_lossy(),
                    "Shared cache cleanup was left off.",
                );
                continue;
            }
            files.push(serde_json::json!({"path":item.path.to_string_lossy(),"hash":item.hash}));
        }
        let dirs = self
            .files
            .dirs
            .iter()
            .filter(|(_, shared)| !*shared || self.shared)
            .map(|(p, _)| p.to_string_lossy())
            .collect::<Vec<_>>();
        serde_json::json!({"processes":[pid,std::process::id()],"files":files,"dirs":dirs,"notes":notes})
    }
}
fn launch(plan: serde_json::Value, task: bool, legacy: bool) -> Result<(), String> {
    let mut buffer = [0u16; 1024];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), 1024) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("Windows system directory unavailable.".into());
    }
    let system = PathBuf::from(String::from_utf16_lossy(&buffer[..len]));
    let mut child = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .current_dir(&system)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            include_str!("remove.ps1"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start Windows PowerShell. {e}"))?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut expect = |expected: &str| -> Result<(), String> {
        let mut line = String::new();
        if output.read_line(&mut line).is_err() || line.trim() != expected {
            return Err(
                "Windows PowerShell could not prepare cleanup. No files were deleted.".into(),
            );
        }
        Ok(())
    };
    expect("READY")?;
    writeln!(input, "{plan}").map_err(|e| e.to_string())?;
    expect("REVIEWED")?;
    if legacy && !unsafe { legacy_startup() } {
        return Err("Startup changed after review. Open Remove Subtle again.".into());
    }
    if task
        && !matches!(
            unsafe { scheduler::schedule(Some(false)) },
            Ok(Status::Missing)
        )
    {
        return Err(
            "Could not remove the startup task. Check Task Scheduler before retrying. Files kept."
                .into(),
        );
    }
    if legacy
        && unsafe {
            !legacy_startup() || RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Subtle")) != 0
        }
    {
        return Err("The previous startup entry could not be removed. Files kept.".into());
    }
    writeln!(input, "REMOVE")
        .map_err(|e| format!("File cleanup stopped after disabling startup. {e}"))?;
    Ok(())
}
