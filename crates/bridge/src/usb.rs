//! Phones on the cable: those that have Android's debugging switched on show it as a part of their own (255, 66, 1).
use crate::{e, Line, Res};
use nusb::{io::{EndpointRead, EndpointWrite}, transfer::{Bulk, Direction, In, Out}, MaybeFuture};
use std::io::{Read, Write};
use std::time::Duration;

struct Usb { r: EndpointRead<Bulk>, w: EndpointWrite<Bulk> }
impl Read for Usb { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.r.read(b) } }
impl Write for Usb { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.w.write(b) } fn flush(&mut self) -> std::io::Result<()> { self.w.flush() } }
impl Line for Usb { fn end(&mut self) -> std::io::Result<()> { self.w.flush_end().map_err(Into::into) } }

/// A phone that hangs on the cable: its number, and what its maker calls it.
#[derive(Clone, Debug, PartialEq)] pub struct Seen { pub id: String, pub name: String, /// it listens; otherwise it is only plugged in
    pub listens: bool }
/// Makers of phones, by the numbers they have at the makers of USB: to say something about one that does not listen yet.
const MAKERS: [u16; 14] = [0x04e8, 0x18d1, 0x2717, 0x22d9, 0x2a70, 0x22b8, 0x0fce, 0x12d1, 0x2d95, 0x0b05, 0x1004, 0x2ae5, 0x29a9, 0x0bb4];
fn adb(d: &nusb::DeviceInfo) -> Option<u8> { d.interfaces().find(|i| (i.class(), i.subclass(), i.protocol()) == (255, 66, 1)).map(|i| i.interface_number()) }
fn id(d: &nusb::DeviceInfo) -> String { d.serial_number().map_or_else(|| format!("{}-{}", d.bus_id(), d.device_address()), String::from) }
pub fn all() -> Res<Vec<Seen>> { Ok(nusb::list_devices().wait().map_err(e)?.filter(|d| adb(d).is_some() || MAKERS.contains(&d.vendor_id())).map(|d| Seen { id: id(&d), name: d.product_string().unwrap_or("").replace('_', " "), listens: adb(&d).is_some() }).collect()) }
pub fn open(who: &str) -> Res<Box<dyn Line>> {
    let d = nusb::list_devices().wait().map_err(e)?.find(|d| id(d) == who && adb(d).is_some()).ok_or("the phone is not there any more")?; let n = adb(&d).unwrap(); let dev = d.open().wait().map_err(e)?; let i = dev.claim_interface(n).wait().map_err(|x| format!("another program holds the phone ({x})"))?;
    let (mut a, mut b) = (None, None); for x in i.descriptor().ok_or("no parts")?.endpoints() { if x.transfer_type() == nusb::descriptors::TransferType::Bulk { match x.direction() { Direction::In => a = Some(x.address()), Direction::Out => b = Some(x.address()) } } } let (a, b) = a.zip(b).ok_or("the phone has no line")?;
    Ok(Box::new(Usb { r: i.endpoint::<Bulk, In>(a).map_err(e)?.reader(16384).with_num_transfers(8), w: i.endpoint::<Bulk, Out>(b).map_err(e)?.writer(16384).with_num_transfers(8).with_write_timeout(Duration::from_secs(20)) }))
}
