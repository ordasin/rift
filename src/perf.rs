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
/// Dato de la barra: rótulo, valor, nivel de 0 a 1 y si es alto (1) o muy alto (2).
pub type Gauge = (&'static str, String, f64, u8);
/// La escala llega a 2 GB de memoria y a la mitad del procesador.
fn gauges(bytes: usize, cpu: f64, pressure: bool) -> [Gauge; 2] {
    let mb = bytes >> 20;
    let level = |v: f64, high: f64, top: f64| u8::from(v >= high) + u8::from(v >= top);
    let size = if mb < 1000 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", mb as f64 / 1024.)
    };
    // Con el equipo casi sin memoria, lo que ocupa RIFT importa antes.
    let ram = level(mb as f64, 1000., 2000.).max(u8::from(pressure && mb >= 400));
    [
        ("RAM", size, (mb as f64 / 2048.).min(1.), ram),
        ("CPU", format!("{cpu:.0} %"), (cpu / 50.).min(1.), level(cpu, 25., 50.)),
    ]
}
#[test]
fn gauge_levels() {
    let g = gauges(144 << 20, 1.4, false);
    assert_eq!((g[0].1.as_str(), g[0].3, g[1].1.as_str(), g[1].3), ("144 MB", 0, "1 %", 0));
    let g = gauges(1536 << 20, 60., false);
    assert_eq!((g[0].1.as_str(), g[0].3, g[1].3), ("1.5 GB", 1, 2));
    assert_eq!(gauges(500 << 20, 0., true)[0].3, 1);
}
impl Meter {
    pub fn gauges(&self) -> [Gauge; 2] {
        let last = self.samples.last().map_or(0, |s| s.1);
        gauges(last, self.cpu, self.pressure)
    }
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
