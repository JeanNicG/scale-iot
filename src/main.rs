mod hardware;
mod logic;

use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    peripherals::Peripherals,
};
use log::{info, error};
use hardware::sensors::Sensors;
use logic::scale::Scale;

fn main() -> Result<()>{
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let p: Peripherals = Peripherals::take()?;
    let sensors: Sensors = Sensors::new(p)?;
    let mut scale: Scale = Scale::new(sensors);
    //scale.calibrate(178.2)?;

    loop {
        match scale.read_weight() {
            Ok(weight) => info!("Weight: {}", weight),
            Err(_) => error!("Error reading from scale!"),
        }

        FreeRtos::delay_ms(500);
    }
}
