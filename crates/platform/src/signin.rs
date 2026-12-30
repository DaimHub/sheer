//! A program that Windows starts in the second in which somebody signs in.
//!
//! What is listed under `Run` in the registry waits until Explorer has come to rest, and then for all that is listed before it: with a
//! dozen programs that can be half a minute. The Task Scheduler starts its own at the same time as Explorer. Everybody may give it tasks
//! that begin when they sign in themselves, without being an administrator. This is a short cut and nothing to rely on: it may be
//! forbidden, or switched off, and now and then Windows leaves one out.
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

/// What it starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Task {
    pub program: String,
    pub arguments: String,
    /// Somebody may have switched it off in the Task Scheduler.
    pub on: bool,
}

/// Everybody who uses this computer has one of their own, but there is only one list for all of them.
fn name(app: &str) -> Result<String> {
    Ok(format!("{app}-{}", crate::util::own_sid().ok_or(Error::empty())?))
}
fn folder() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let here = VARIANT::default();
        s.Connect(&here, &here, &here, &here)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}

fn find(app: &str) -> Result<IRegisteredTask> {
    unsafe { folder()?.GetTask(&BSTR::from(name(app)?)) }
}
/// `None`: there is none, or nobody can tell.
pub fn get(app: &str) -> Option<Task> {
    unsafe {
        let t = find(app).ok()?;
        let a: IExecAction = t.Definition().ok()?.Actions().ok()?.get_Item(1).ok()?.cast().ok()?;
        let (mut program, mut arguments) = (BSTR::new(), BSTR::new());
        a.Path(&mut program).ok()?;
        a.Arguments(&mut arguments).ok()?;
        Some(Task { program: program.to_string(), arguments: arguments.to_string(), on: t.Enabled().is_ok_and(|on| on.as_bool()) })
    }
}
/// `about` is for whoever finds it in the Task Scheduler.
pub fn set(app: &str, t: &Task, about: &str) -> Result<()> {
    let who = crate::util::own_sid().ok_or(Error::empty())?;
    // Nobody else may change what is started for this user. Said here, because what an administrator makes would not be theirs.
    let rights = VARIANT::from(BSTR::from(format!("D:(A;;FA;;;{who})(A;;FA;;;SY)(A;;FA;;;BA)")));
    let as_written = VARIANT::default();
    unsafe {
        folder()?.RegisterTask(&BSTR::from(name(app)?), &BSTR::from(written(t, app, about, &who)), TASK_CREATE_OR_UPDATE.0, &as_written, &as_written, TASK_LOGON_INTERACTIVE_TOKEN, &rights).map(drop)
    }
}
pub fn remove(app: &str) -> Result<()> {
    unsafe { folder()?.DeleteTask(&BSTR::from(name(app)?), 0) }
}

/// The way the scheduler keeps it. It would rather wait on a battery, end what takes longer than three days, and let other programs go first.
fn written(t: &Task, app: &str, about: &str, who: &str) -> String {
    let [app, about, program, arguments] = [app, about, &t.program, &t.arguments].map(plain);
    format!(
        r#"<?xml version="1.0"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>{app}</Author><Description>{about}</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{who}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="User"><UserId>{who}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings>
<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<AllowHardTerminate>false</AllowHardTerminate>
<Enabled>{on}</Enabled>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
<Priority>4</Priority>
</Settings>
<Actions Context="User"><Exec><Command>{program}</Command><Arguments>{arguments}</Arguments></Exec></Actions>
</Task>"#,
        on = t.on
    )
}
/// Text between two marks.
fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_reads_like_what_was_meant() {
        let t = Task { program: r"C:\Tom & Jerry\<x>\sheer.exe".into(), arguments: "--signed-in".into(), on: false };
        let xml = written(&t, "Sheer", "Start & run", "S-1-5-21-1-2-3-1001");
        for part in
            [r"<Command>C:\Tom &amp; Jerry\&lt;x&gt;\sheer.exe</Command>", "<Arguments>--signed-in</Arguments>", "<Description>Start &amp; run</Description>", "<Enabled>false</Enabled>\n<Exec"]
        {
            assert!(xml.contains(part), "{part} in {xml}");
        }
        // The one who signs in is the one it runs as.
        assert_eq!(xml.matches("<UserId>S-1-5-21-1-2-3-1001</UserId>").count(), 2);
    }
    /// A name that nobody else has. It starts nothing: it is gone before anybody signs in.
    fn test(n: u32) -> (String, Task) {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        (format!("Sheer test {n} {}", std::process::id()), Task { program: r"C:\No such folder & file\sheer.exe".into(), arguments: "--signed-in".into(), on: true })
    }
    #[test]
    fn a_task_comes_and_goes() {
        let (app, mut t) = test(1);
        let on = || find(&app).ok().map(|t| unsafe { t.Enabled() }.unwrap().as_bool());
        assert_eq!(on(), None);
        assert!(remove(&app).is_err(), "there is nothing to remove");
        for is in [true, false, true] {
            t.on = is;
            set(&app, &t, "A test of Sheer").unwrap();
            assert_eq!(on(), Some(is));
        }
        remove(&app).unwrap();
        assert_eq!(on(), None);
    }
    /// Not under Wine, which forgets what a task starts.
    #[test]
    fn what_a_task_starts_can_be_read_again() {
        let (app, mut t) = test(2);
        assert_eq!(get(&app), None);
        for more in ["", " x", " \"y z\""] {
            t.arguments += more;
            set(&app, &t, "A test of Sheer").unwrap();
            assert_eq!(get(&app), Some(t.clone()));
        }
        remove(&app).unwrap();
        assert_eq!(get(&app), None);
    }
}
