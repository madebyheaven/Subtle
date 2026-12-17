// Task Scheduler XML uses separate fields for the executable and its arguments.
pub fn definition(sid: &str, exe: &str, directory: &str) -> String {
    fn escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    let exe = escape(exe);
    let directory = escape(directory);
    format!(
        r#"<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Start Subtle in the notification area at sign-in</Description></RegistrationInfo>
<Triggers>
<LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><Delay>PT1S</Delay></LogonTrigger>
<SessionStateChangeTrigger><Enabled>true</Enabled><StateChange>ConsoleConnect</StateChange><UserId>{sid}</UserId><Delay>PT1S</Delay></SessionStateChangeTrigger>
</Triggers>
<Principals><Principal id="User"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<Enabled>true</Enabled><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
<Actions Context="User"><Exec><Command>{exe}</Command><Arguments>--tray</Arguments><WorkingDirectory>{directory}</WorkingDirectory></Exec></Actions>
</Task>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_path() {
        let xml = definition("S-1-5-21-1", r"D:\A & B\Subtle.exe", r"D:\A & B");
        assert!(xml.contains(r"<Command>D:\A &amp; B\Subtle.exe</Command><Arguments>--tray</Arguments><WorkingDirectory>D:\A &amp; B</WorkingDirectory>"));
    }
    #[test]
    fn interactive_session() {
        let xml = definition("S-1-5-21-1", "app", "dir");
        assert_eq!(xml.matches("<UserId>S-1-5-21-1</UserId>").count(), 3);
        for field in [
            "<LogonTrigger>",
            ">ConsoleConnect<",
            ">InteractiveToken<",
            ">LeastPrivilege<",
            ">IgnoreNew<",
            "<DisallowStartIfOnBatteries>false",
            "<StopIfGoingOnBatteries>false",
            "<ExecutionTimeLimit>PT0S",
        ] {
            assert!(xml.contains(field));
        }
    }
}
