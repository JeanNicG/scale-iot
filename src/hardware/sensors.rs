use anyhow::{anyhow, Result};
use hx711::Hx711;
use nb::block;
use esp_idf_hal::{
    delay::Ets,
    gpio::{PinDriver, Pull, Input, Output},
    peripherals::Peripherals,
};

pub struct Sensors {
    hx: Hx711<Ets, PinDriver<'static, Input>, PinDriver<'static, Output>>,
}

impl Sensors {
    pub fn new(p: Peripherals) -> Result<Self> {
        let dout = PinDriver::input(p.pins.gpio17, Pull::Up)?;
        let sck = PinDriver::output(p.pins.gpio16)?;

        let hx = Hx711::new(Ets, dout, sck)
            .map_err(|e| anyhow!("HX711 init failed: {:?}", e))?;

        Ok(Self { hx })
    }

    pub fn read(&mut self) -> Result<i32> {
        let value = block!(self.hx.retrieve())
            .map_err(|e| anyhow!("HX711 retrieve failed: {:?}", e))?;

        Ok(value)
    }
}