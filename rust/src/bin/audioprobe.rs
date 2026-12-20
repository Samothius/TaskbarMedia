
#[path = "../render.rs"] mod render;
#[path = "../config.rs"] mod config;
#[path = "../win.rs"] mod win;
#[path = "../mixer.rs"] mod mixer;

fn main() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let args: Vec<String> = std::env::args().collect();
    let mut m = mixer::Mixer::new();
    m.reload("");
    if args.len() >= 2 && args[1] == "set-default" {
        let pref = &args[2];
        let id = m.devices.iter().find(|d| d.id.contains(pref.as_str())).map(|d| d.id.clone());
        match id { Some(i) => { let ok = unsafe { mixer::set_default_device(&i) }; println!("set-default ok={}", ok); }, None => println!("device not found") }
        m.reload("");
    }
    if args.len() >= 5 && args[1] == "set-app" {
        // set-app <device-id-substr> <app-name> <volume>
        let dev = m.devices.iter().position(|d| d.id.contains(args[2].as_str()));
        if let Some(di) = dev {
            m.selected = di;
            let ai = m.devices[di].apps.iter().position(|a| a.name.eq_ignore_ascii_case(&args[3]));
            if let Some(ai) = ai {
                let v: f32 = args[4].parse().unwrap_or(1.0);
                m.set_app_volume(ai, v);
                println!("set {} -> {}", args[3], v);
            } else { println!("app not found"); }
        }
        m.reload("");
    }
    if args.len() >= 5 && args[1] == "mute-app" {
        let dev = m.devices.iter().position(|d| d.id.contains(args[2].as_str()));
        if let Some(di) = dev {
            m.selected = di;
            let ai = m.devices[di].apps.iter().position(|a| a.name.eq_ignore_ascii_case(&args[3]));
            if let Some(ai) = ai { m.set_app_muted(ai, args[4] == "1"); println!("muted {} -> {}", args[3], args[4]); }
        }
        m.reload("");
    }
    for d in &m.devices {
        println!("DEVICE{} [{}] vol={:.2} muted={} id={}", if d.is_default {" *"} else {""}, d.name, d.volume, d.muted, d.id);
        for a in &d.apps {
            println!("    app {:<22} vol={:.2} muted={} active={} icon={} key={}", a.name, a.volume, a.muted, a.active, a.icon.is_some(), a.key.chars().take(48).collect::<String>());
        }
    }
}
