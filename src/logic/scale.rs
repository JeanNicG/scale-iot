use crate::hardware::sensors::Sensors;
use esp_idf_hal::delay::FreeRtos;
use anyhow::Result;

pub struct Calibration {
    offset: i32,
    factor: f32,
}
#[derive(Debug)]
pub enum ScaleState {
    DeepSleep,
    Booting,
    Idle,
    Measuring,
    Transmitting,
    Error
}
#[derive(Debug)]
pub enum Event {
    MovementDetected,
    HardwareInitialized,
    HardwareFault,
    LoadDetected,
    InactivityTimeout,
    WeightStabilized,
    LoadRemoved,
    SyncSuccess,
    SyncFailed
}

pub struct Scale {
    sensors: Sensors,
    calibration: Calibration,
    scale_state: ScaleState,
}

impl Scale {
    pub fn new(sensors: Sensors) -> Self {
        Self {
            sensors,
            calibration: Calibration { offset: -350766, factor: -10937.3574 },
            scale_state: ScaleState::DeepSleep,
        }
    }

    pub fn scale_fsm(&mut self, event: Event) {
        match (&self.scale_state, event) {
            (&ScaleState::DeepSleep, Event::MovementDetected) => self.scale_state = ScaleState::Booting,
            (&ScaleState::Booting, Event::HardwareInitialized) => self.scale_state = ScaleState::Idle,
            (&ScaleState::Booting, Event::HardwareFault) => self.scale_state = ScaleState::Error,
            (&ScaleState::Idle, Event::LoadDetected) => self.scale_state = ScaleState::Measuring,
            (&ScaleState::Idle, Event::InactivityTimeout) => self.scale_state = ScaleState::DeepSleep,
            (&ScaleState::Measuring, Event::WeightStabilized) => self.scale_state = ScaleState::Transmitting,
            (&ScaleState::Measuring, Event::InactivityTimeout) => self.scale_state = ScaleState::DeepSleep,
            (&ScaleState::Transmitting, Event::SyncSuccess) => self.scale_state = ScaleState::Idle,
            (&ScaleState::Transmitting, Event::SyncFailed) => self.scale_state = ScaleState::Error,
            (state, unexpected_event) => {
                log::warn!("Ignored event {:?} while in state {:?}", unexpected_event, state);
            }
        }
    }

    pub fn read_weight(&mut self) -> Result<f32> {
        let raw_weight = self.sensors.read()?;
        let weight = raw_weight - self.calibration.offset;
        Ok(weight as f32 / self.calibration.factor)
    }

    pub fn calibrate(&mut self, calibration_weight:f32) -> Result<()> {
        log::info!("Calibration starting in 3 seconds, ensure the scale is EMPTY.");
        FreeRtos::delay_ms(3000);

        self.find_offset(50)?;
        log::info!("Calibration complete: {}. Now place a known weight.", self.calibration.offset);
        log::info!("Mesure starting in 5 seconds, Place {} on the scale.", calibration_weight);
        FreeRtos::delay_ms(5000);

        self.find_scale_factor(50, calibration_weight)?;
        log::info!("Calibration complete! Scale Factor: {:.4}", self.calibration.factor);
        Ok(())
    }

    fn find_offset(&mut self, sample_size: i32) -> Result<()> {
        let mut sum: i64 = 0;
        for i in 0..sample_size {
            sum += self.sensors.read()? as i64;
            FreeRtos::delay_ms(100);
            println!("Tare progress: {}/{}", i + 1, sample_size);
        }
        let avg: i32 = (sum / sample_size as i64) as i32;
        self.calibration.offset = avg;
        Ok(())
    }

    fn find_scale_factor(&mut self, sample_size: i32, calibration_weight: f32) -> Result<()> {
        let mut sum: i64 = 0;
        for i in 0..sample_size {
            sum += self.sensors.read()? as i64;
            FreeRtos::delay_ms(100);
            println!("Reading weight: {}/{}", i + 1, sample_size);
        }
        let average_reading: i32 = (sum / sample_size as i64) as i32;
        let reading_minus_offset: i32 = average_reading - self.calibration.offset;
        self.calibration.factor = reading_minus_offset as f32 / calibration_weight;
        Ok(())
    }
}