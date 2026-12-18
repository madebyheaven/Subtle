use super::*;
use windows::{
    core::{Error, Interface, Result, BSTR, PWSTR},
    Win32::System::{Com::*, TaskScheduler::*, Variant::VARIANT},
};
use windows_sys::Win32::Security::{
    Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_USER,
};

pub(super) unsafe fn current_sid() -> Result<String> {
    // GetCurrentProcessToken() pseudo-handle, valid on Windows 8 and newer.
    let mut data = [0usize; 32];
    let mut size = 0;
    if GetTokenInformation(
        -4isize as HANDLE,
        TokenUser,
        data.as_mut_ptr().cast(),
        size_of_val(&data) as u32,
        &mut size,
    ) == 0
    {
        return Err(Error::from_thread());
    }
    let user = &*data.as_ptr().cast::<TOKEN_USER>();
    let mut sid = null_mut();
    if ConvertSidToStringSidW(user.User.Sid, &mut sid) == 0 {
        return Err(Error::from_thread());
    }
    let value = String::from_utf16_lossy(PWSTR(sid).as_wide());
    LocalFree(sid.cast());
    Ok(value)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Status {
    Missing,
    Other,
    Disabled,
    Enabled,
}
unsafe fn update(change: Option<bool>) -> Result<Status> {
    let sid = current_sid()?;
    let name = BSTR::from(format!("Subtle_{sid}"));
    let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
    let empty = VARIANT::default();
    service.Connect(&empty, &empty, &empty, &empty)?;
    let root = service.GetFolder(&BSTR::from("\\"))?;
    let exe = env::current_exe().map_err(|_| Error::from_thread())?;
    let path = exe.to_string_lossy();
    if change == Some(true) {
        let xml = crate::logon::definition(&sid, &path, &exe.parent().unwrap().to_string_lossy());
        root.RegisterTask(
            &name,
            &BSTR::from(xml),
            TASK_CREATE_OR_UPDATE.0,
            &empty,
            &empty,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &empty,
        )?;
    }
    let task = match root.GetTask(&name) {
        Ok(task) => task,
        Err(e) if e.code().0 as u32 == 0x80070002 && change != Some(true) => {
            return Ok(Status::Missing)
        }
        Err(e) => return Err(e),
    };
    let actions = task.Definition()?.Actions()?;
    let mut count = 0;
    actions.Count(&mut count)?;
    if count != 1 {
        return Ok(Status::Other);
    }
    let action: IExecAction = actions.get_Item(1)?.cast()?;
    let mut file = BSTR::new();
    let mut args = BSTR::new();
    action.Path(&mut file)?;
    action.Arguments(&mut args)?;
    if !file.to_string().eq_ignore_ascii_case(&path) || args != "--tray" {
        return Ok(Status::Other);
    }
    if change == Some(false) {
        root.DeleteTask(&name, 0)?;
        return Ok(Status::Missing);
    }
    Ok(if task.Enabled()?.as_bool() {
        Status::Enabled
    } else {
        Status::Disabled
    })
}

pub(super) unsafe fn schedule(change: Option<bool>) -> Result<Status> {
    let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    if hr.is_err() && hr.0 as u32 != 0x80010106 {
        return Err(hr.into());
    }
    let result = update(change);
    if hr.is_ok() {
        CoUninitialize();
    }
    result
}

pub(super) unsafe fn scheduled() -> bool {
    matches!(schedule(None), Ok(Status::Enabled))
}
pub(super) unsafe fn startup() -> bool {
    scheduled() || legacy_startup()
}
pub(super) unsafe fn set_startup(on: bool) {
    match schedule(Some(on)){
        Ok(actual) if actual==if on{Status::Enabled}else{Status::Missing}=>{
            if legacy_startup() && RegDeleteKeyValueW(HKEY_CURRENT_USER,RUN,w!("Subtle"))!=0 {
                warn("Windows could not remove the previous startup entry. Check Startup apps in Windows Settings.");
            }
        }
        Ok(_)=>warn("Windows did not enable the Subtle task. Check Task Scheduler."),
        Err(e)=>warn(&format!("Could not change Subtle startup. Check that Task Scheduler is running. If access is denied, run Subtle as administrator and try again.\n\n{e}")),
    }
}
