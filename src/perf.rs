use super::*;
use windows_sys::Win32::System::{
    Diagnostics::ToolHelp::*, ProcessStatus::*, SystemInformation::*, Threading::*,
};
#[derive(Default)]
pub struct Meter {
    pub cpu: f64,
    pub samples: Vec<(f64, usize)>,
    pub ws: usize,
    pub private: usize,
    pub commit: usize,
    prev: std::collections::HashMap<u32, u64>,
    last: Option<Instant>,
    pub text: String,
    pub playing: bool,
    pub pressure: bool,
}
fn ticks(x: FILETIME) -> u64 {
    (x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64
}
impl Meter {
    pub unsafe fn sample(&mut self, extra: &[String]) {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as _;
        let mut more = Process32FirstW(snap, &mut entry);
        let mut children = vec![];
        self.playing = false;
        while more != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            let mut name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            name.make_ascii_lowercase();
            self.playing |= matches!(
                name.as_str(),
                "cs2.exe"
                    | "valorant-win64-shipping.exe"
                    | "fortniteclient-win64-shipping.exe"
                    | "league of legends.exe"
                    | "gta5.exe"
                    | "gta5_enhanced.exe"
                    | "r5apex.exe"
                    | "eldenring.exe"
                    | "dota2.exe"
                    | "rocketleague.exe"
                    | "overwatch.exe"
                    | "pubg.exe"
                    | "tslgame.exe"
                    | "cyberpunk2077.exe"
                    | "minecraft.windows.exe"
                    | "robloxplayerbeta.exe"
                    | "forzahorizon5.exe"
            ) || extra.contains(&name);
            if name == "msedgewebview2.exe" {
                children.push((entry.th32ParentProcessID, entry.th32ProcessID))
            }
            more = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
        let mut ids = vec![GetCurrentProcessId()];
        let mut k = 0;
        while k < ids.len() {
            for &(parent, id) in &children {
                if parent == ids[k] && !ids.contains(&id) {
                    ids.push(id)
                }
            }
            k += 1
        }
        let mut memory = 0;
        self.private = 0;
        self.commit = 0;
        let mut valid = true;
        let mut delta = 0;
        let mut next = std::collections::HashMap::new();
        for id in ids {
            let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, id);
            if p.is_null() {
                continue;
            }
            let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
            let ptr = (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast();
            if GetProcessMemoryInfo(p, ptr, size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as _) != 0
                && m.PrivateWorkingSetSize > 0
            {
                self.private += m.PrivateWorkingSetSize;
            } else {
                valid = false;
                GetProcessMemoryInfo(p, ptr, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as _);
            }
            self.commit += m.PrivateUsage;
            memory += m.WorkingSetSize;
            let [mut a, mut b, mut c, mut d] = [FILETIME::default(); 4];
            if GetProcessTimes(p, &mut a, &mut b, &mut c, &mut d) != 0 {
                let t = ticks(c) + ticks(d);
                if let Some(old) = self.prev.get(&id) {
                    delta += t.saturating_sub(*old)
                }
                next.insert(id, t);
            }
            CloseHandle(p);
        }
        let now = Instant::now();
        let elapsed = self
            .last
            .replace(now)
            .map_or(1., |v| now.duration_since(v).as_secs_f64().max(0.01));
        self.prev = next;
        let cpu = delta as f64
            / 100000.
            / elapsed
            / std::thread::available_parallelism().map_or(1, usize::from) as f64;
        self.cpu = cpu;
        self.samples
            .push((cpu, if valid { self.private } else { memory }));
        if self.samples.len() > 48 {
            self.samples.remove(0);
        }
        self.ws = memory;
        self.text = if valid {
            format!("{} MiB priv.   {:.1}% CPU", self.private / 1048576, cpu)
        } else {
            format!("{} MiB total   {:.1}%", memory / 1048576, cpu)
        };
        let mut mem = MEMORYSTATUSEX::default();
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as _;
        self.pressure = GlobalMemoryStatusEx(&mut mem) != 0 && mem.dwMemoryLoad >= 85;
    }
}
