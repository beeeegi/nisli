use crate::store;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JobObjectCpuRateControlInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

static JOB: AtomicIsize = AtomicIsize::new(0);

pub const SPEEDS: [(&str, u32); 5] = [("64 KB/s", 64), ("256 KB/s", 256), ("1 MB/s", 1024), ("4 MB/s", 4096), ("16 MB/s", 16384)];

pub fn start() {
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if !job.is_null() && AssignProcessToJobObject(job, GetCurrentProcess()) != 0 {
            JOB.store(job as isize, Ordering::Relaxed);
        }
    }
    apply();
}

pub fn ready() -> bool {
    JOB.load(Ordering::Relaxed) != 0
}

pub fn flag(key: &str) -> bool {
    store::setting(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn cpu() -> u32 {
    store::setting("cpu_pct").and_then(|v| v.as_u64()).unwrap_or(50).clamp(5, 100) as u32
}

pub fn net() -> u32 {
    store::setting("net_kb").and_then(|v| v.as_u64()).unwrap_or(4096) as u32
}

pub fn net_rate() -> Option<f64> {
    flag("net_on").then(|| net() as f64 * 1024.0)
}

pub fn speed() -> &'static str {
    let now = net();
    SPEEDS.iter().find(|s| s.1 == now).unwrap_or(&SPEEDS[3]).0
}

pub fn apply() {
    let job = JOB.load(Ordering::Relaxed) as HANDLE;
    if job.is_null() {
        return;
    }
    let flags = match (flag("cpu_on"), flag("cpu_hard")) {
        (false, _) => 0,
        (true, false) => JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        (true, true) => JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    };
    let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
        ControlFlags: flags,
        Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 { CpuRate: cpu() * 100 },
    };
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectCpuRateControlInformation,
            (&info as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        );
    }
}

pub fn release() {
    let job = JOB.load(Ordering::Relaxed) as HANDLE;
    if job.is_null() {
        return;
    }
    let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION { ControlFlags: 0, Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 { CpuRate: 0 } };
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectCpuRateControlInformation,
            (&info as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        );
    }
}

pub fn members() -> Vec<usize> {
    use windows_sys::Win32::System::JobObjects::{JobObjectBasicProcessIdList, QueryInformationJobObject};
    let job = JOB.load(Ordering::Relaxed) as HANDLE;
    if job.is_null() {
        return Vec::new();
    }
    let mut buf = vec![0usize; 260];
    let ok = unsafe { QueryInformationJobObject(job, JobObjectBasicProcessIdList, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, std::ptr::null_mut()) };
    if ok == 0 {
        return Vec::new();
    }
    let count = (buf[0] >> 32) as usize;
    buf[1..1 + count.min(258)].to_vec()
}
