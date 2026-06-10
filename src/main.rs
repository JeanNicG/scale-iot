mod hardware;
mod logic;

use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    peripherals::Peripherals,
};

use hardware::sensors::Sensors;
use logic::scale::{Scale, Event, ScaleState};

fn main() -> Result<()>{
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let p: Peripherals = Peripherals::take()?;
    let sensors: Sensors = Sensors::new(p)?;
    let mut scale: Scale = Scale::new(sensors);
    //scale.calibrate(178.2)?;
    loop {
        match scale.get_state() {
            ScaleState::DeepSleep => {
                // TODO make mouvement sensor detection
                scale.update_fsm(Event::MovementDetected);
            }
            ScaleState::Booting => {
                // Todo Make real bootting sequence
                scale.update_fsm(Event::HardwareInitialized);
            }
            ScaleState::Idle => {
                match scale.load_detected() {
                    Ok(true) => {
                        scale.update_fsm(Event::LoadDetected);
                    }
                    Ok(false) => {
                        // Idle
                    }
                    Err(e) => {
                        log::error!("Error while load_detected ")
                    }
                }
            }
            ScaleState::Measuring => {
                match scale.stable_reading() {
                    Ok(weight) => {
                        log::info!("Stable weight: {}", weight);
                        scale.update_fsm(Event::WeightStabilized);
                    }
                    Err(e) => {
                        log::error!("Error while Measuring")
                    }
                }
            }
            ScaleState::Transmitting => {
                // TODO send to screen and server
                let sync_successful = true; 

                if sync_successful {
                    scale.update_fsm(Event::SyncSuccess);
                } else {
                    scale.update_fsm(Event::SyncFailed);
                }
            }
            ScaleState::Error => {
                log::error!("Scale is in an Error state. Waiting before reset...");
                // TODO recover strategie
            }
        }
        FreeRtos::delay_ms(500);
    }
}
