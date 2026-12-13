use image::Rgba;
use std::time::Duration;

pub const VID: u16 = 0x33c3;
pub const PID: u16 = 0xf101;
pub const EP_OUT: u8 = 0x02;
pub const EP_IN: u8 = 0x81;
pub const W: u32 = 360;
pub const H: u32 = 960;
pub const MAGIC: u32 = 0xa1c62b01;
pub const TIMEOUT: Duration = Duration::from_secs(5);

pub const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
pub const ACCENT: Rgba<u8> = Rgba([130, 210, 255, 255]);
pub const GRAY: Rgba<u8> = Rgba([170, 170, 190, 210]);
pub const BUBBLE: Rgba<u8> = Rgba([18, 18, 18, 160]);
pub const BUBBLE_INNER: Rgba<u8> = Rgba([26, 26, 26, 170]);
