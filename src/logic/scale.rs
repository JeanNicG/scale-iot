use crate::hardware::sensors::Sensors;
use esp_idf_hal::{delay::FreeRtos};
use anyhow::{Ok, Result};

pub struct Calibration {
    offset: i32,
    factor: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    pub fn update_fsm(&mut self, event: Event) {
        match (&self.scale_state, event) {
            (&ScaleState::DeepSleep, Event::MovementDetected) => {
                log::info!("Event::MovementDetected. NextState::Booting");
                self.action_wake_hardware();
                self.scale_state = ScaleState::Booting;
            }
            (&ScaleState::Booting, Event::HardwareInitialized) => {
                log::info!("Event::HardwareInitialized. NextState::Idle");
                self.scale_state = ScaleState::Idle;
            }
            (&ScaleState::Booting, Event::HardwareFault) => {
                log::error!("Event::HardwareFault. NextState::Error");
                self.scale_state = ScaleState::Error;
            }
            (&ScaleState::Idle, Event::LoadDetected) => {
                log::info!("Event::LoadDetected. NextState::Measuring");
                self.scale_state = ScaleState::Measuring;
            }
            (&ScaleState::Idle, Event::InactivityTimeout) => {
                log::info!("Event::InactivityTimeout. NextState::DeepSleep");
                self.action_enter_deep_sleep();
                self.scale_state = ScaleState::DeepSleep;
            }
            (&ScaleState::Measuring, Event::WeightStabilized) => {
                log::info!("Event::WeightStabilized. NextState::Transmitting");
                self.action_transmit_data();
                self.scale_state = ScaleState::Transmitting;
            }
            (&ScaleState::Measuring, Event::InactivityTimeout) => {
                log::info!("Event::InactivityTimeout. NextState::DeepSleep");
                self.action_enter_deep_sleep();
                self.scale_state = ScaleState::DeepSleep;
            }
            (&ScaleState::Transmitting, Event::SyncSuccess) => {
                log::info!("Event::SyncSuccess. NextState::Idle");
                self.scale_state = ScaleState::Idle;
            }
            (&ScaleState::Transmitting, Event::SyncFailed) => {
                log::error!("Event::SyncFailed. NextState::Error");
                self.scale_state = ScaleState::Error;
            }
            (state, unexpected_event) => {
                log::warn!("Ignored event {:?} while in state {:?}", unexpected_event, state);
            }
        }
    }
    
    pub fn load_detected(&mut self) -> Result<bool> {
        let variation_threshold: f32 = 15.0;
        let number_of_consecutive_reading: i32 = 5;
        let mut baseline: f32 = self.read_weight()?;
        let mut consecutive_variation: i32 = 0;
        while consecutive_variation <= number_of_consecutive_reading {
            FreeRtos::delay_ms(50);
            let current_weight: f32 = self.read_weight()?;
            let variation: f32 = (current_weight - baseline ).abs();
            if variation > variation_threshold {
                consecutive_variation += 1;
            } else {
                consecutive_variation = 0;
                baseline = current_weight;
            }

        }
        Ok(true)
    }

    pub fn stable_reading(&mut self) -> Result<f32> {
        let stability_threshold: f32 = 1.0; 
        let number_of_consecutive_readings: i32 = 20;

        let mut previous_weight: f32 = self.read_weight()?;
        let mut consecutive_stable_readings: i32 = 0;
        
        while consecutive_stable_readings <= number_of_consecutive_readings {
            FreeRtos::delay_ms(50);
            let current_weight = self.read_weight()?;
            log::info!("current_weight {}", current_weight);
            let variation: f32 = (current_weight - previous_weight).abs();
            if variation <= stability_threshold {
                consecutive_stable_readings += 1;
            } else {
                consecutive_stable_readings = 0;
            }
            previous_weight = current_weight;
        }
        
        Ok(previous_weight)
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

    fn action_wake_hardware(&mut self) {
        log::info!("Waking up hardware from Deep Sleep...");
        // Todo
    }

    fn action_enter_deep_sleep(&mut self) {
        log::info!("Inactivity timeout. Powering down to Deep Sleep...");
        // Todo
    }

    fn action_transmit_data(&mut self) {
        log::info!("Weight stabilized. Preparing to transmit...");
        // Todo: trigger async MQTT/HTTP task
    }

    pub fn get_state(&self) -> ScaleState {
        self.scale_state
    }
}