use crate::constants::*;
use rusb::{Context, DeviceHandle, UsbContext};

pub fn open_device(ctx: &Context) -> rusb::Result<DeviceHandle<Context>> {
    let handle = ctx
        .open_device_with_vid_pid(VID, PID)
        .ok_or(rusb::Error::NotFound)?;
    for iface in 0..2u8 {
        if let Ok(true) = handle.kernel_driver_active(iface) {
            let _ = handle.detach_kernel_driver(iface);
        }
    }
    handle.claim_interface(0)?;
    println!("Display connected  {}x{}", W, H);
    Ok(handle)
}

pub fn build_header(jpeg_size: u32) -> [u8; 20] {
    let mut h = [0u8; 20];
    h[0..4].copy_from_slice(&MAGIC.to_le_bytes());
    h[4..6].copy_from_slice(&0u16.to_le_bytes());
    h[6..8].copy_from_slice(&(W as u16).to_le_bytes());
    h[8..12].copy_from_slice(&MAGIC.to_le_bytes());
    h[12..16].copy_from_slice(&jpeg_size.to_le_bytes());
    h[16..20].copy_from_slice(&0u32.to_le_bytes());
    h
}

pub fn send_frame(handle: &DeviceHandle<Context>, jpeg: &[u8]) -> rusb::Result<()> {
    handle.write_bulk(EP_OUT, &build_header(jpeg.len() as u32), TIMEOUT)?;
    for chunk in jpeg.chunks(16 * 1024) {
        handle.write_bulk(EP_OUT, chunk, TIMEOUT)?;
    }
    let mut buf = [0u8; 64];
    let _ = handle.read_bulk(EP_IN, &mut buf, std::time::Duration::from_millis(10));
    Ok(())
}
