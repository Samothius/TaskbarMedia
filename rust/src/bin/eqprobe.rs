
#[path = "../viz.rs"] mod viz;
fn main() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let secs: f32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);
    let mut v = viz::Viz::new();
    if !v.avail { println!("viz unavailable"); return; }
    let mut peak = [0.0f32; viz::BARS];
    let mut sum = [0.0f32; viz::BARS];
    let mut n = 0u32;
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs_f32() < secs {
        let got = v.pull();
        v.update(got);
        for i in 0..viz::BARS { peak[i] = peak[i].max(v.amps[i]); sum[i] += v.amps[i]; }
        n += 1;
        std::thread::sleep(std::time::Duration::from_millis(33));
    }
    print!("avg:");
    for i in 0..viz::BARS { print!(" {:.4}", sum[i] / n.max(1) as f32); }
    print!("\npeak:");
    for i in 0..viz::BARS { print!(" {:.4}", peak[i]); }
    println!();
}
