use crate::commands::util::{next_sample_path, read_label};
use crate::error;
use audio::wav::WAV;
use audio::{
    InputDevice, Reader,
    device::{finalize, initialize, select_mic, start_live_capture},
};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, atomic::AtomicBool, atomic::Ordering};
use std::thread;

pub fn run() -> Result<(), error::Error> {
    initialize()?;

    let mic = select_mic()?;
    let mut reader = mic.reader()?;
    let format = reader.format()?;

    let label = read_label()?;
    let samples_dir = Path::new("samples");
    fs::create_dir_all(samples_dir)?;

    let data: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));

    loop {
        let data_clone = Arc::clone(&data);

        println!("Press Enter to start recording (or type q to quit):");
        let mut start_input = String::new();
        io::stdin().read_line(&mut start_input)?;
        if start_input.trim().eq_ignore_ascii_case("q") {
            break;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);

        println!("Recording... Press Enter to stop capture.");
        thread::spawn(move || {
            let mut stop_input = String::new();
            let _ = io::stdin().read_line(&mut stop_input);
            stop_clone.store(true, Ordering::Relaxed);
        });

        start_live_capture(&mut reader, &stop, move |d: Vec<u8>| {
            if let Ok(mut guard) = data_clone.lock() {
                guard.extend_from_slice(&d);
            }
        })?;

        let output_path = next_sample_path(samples_dir, &label)?;
        let data = data
            .lock()
            .map_err(|_| error::Error::General(String::from("Failed to lock pcm buffer")))?;
        let wav = WAV::from_bytes(&format, &data);

        wav.write_to_path(output_path.to_str().unwrap_or("recording.wav"))?;
        println!("Saved WAV: {}", output_path.display());
    }

    finalize();
    Ok(())
}

fn read_label() -> Result<String, error::Error> {
    println!("Enter keyword label (default: deborah):");
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let trimmed = input.trim();
    let label = if trimmed.is_empty() {
        String::from("deborah")
    } else {
        sanitize_label(trimmed)
    };
    Ok(label)
}

fn sanitize_label(label: &str) -> String {
    let mut out = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c.to_ascii_lowercase());
        } else if c.is_whitespace() {
            out.push('_');
        }
    }
    if out.is_empty() {
        String::from("deborah")
    } else {
        out
    }
}

fn next_sample_path(dir: &Path, label: &str) -> Result<PathBuf, error::Error> {
    let mut max_index: u32 = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let prefix = format!("{}_", label);
        if !name.starts_with(&prefix) || !name.ends_with(".wav") {
            continue;
        }
        let number_part = &name[prefix.len()..name.len() - 4];
        if number_part.len() != 4 {
            continue;
        }
        if let Ok(value) = number_part.parse::<u32>() {
            if value > max_index {
                max_index = value;
            }
        }
    }

    let next_index = max_index + 1;
    let filename = format!("{}_{:04}.wav", label, next_index);
    Ok(dir.join(filename))
}
