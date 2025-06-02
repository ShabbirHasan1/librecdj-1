mod app;
mod colors;
#[macro_use]
mod egui_extension;
mod gradient;
mod key_handling;
mod widgets;

use crate::app::App;
use anyhow::{Context, Result};
use libbackend::{
    audio_engine::{AudioEngine, AudioEngineCommand, AudioEngineToGUIMessage},
    backend::Backend,
    jack::JackBackend,
};

fn main() -> Result<(), anyhow::Error> {
    tracing_subscriber::fmt::init();

    let (backend, jack_backend) = start_backend()?;

    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "librecdj",
        native_options,
        Box::new(|cc| Ok(Box::new(App::new(cc, backend, jack_backend)?))),
    )
    .context("Failed starting gui")?;
    Ok(())
}

fn start_backend() -> Result<(Backend, JackBackend), anyhow::Error> {
    let (to_gui_tx, from_audio_rx) = rtrb::RingBuffer::<AudioEngineToGUIMessage>::new(2048);
    let (to_audio_tx, from_gui_rx) = rtrb::RingBuffer::<AudioEngineCommand>::new(2048);
    let audio_engine = AudioEngine::new(to_gui_tx, from_gui_rx);
    let jack_backend = JackBackend::new(audio_engine)?;
    let backend = Backend::new(from_audio_rx, to_audio_tx);
    Ok((backend, jack_backend))
}
