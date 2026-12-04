//! Windows backend: the studio signed KMDF driver.
//!
//! * Install and uninstall use the primitive driver INF that ships in the
//!   studio's sensor package (`DefaultInstall` and `DefaultUninstall`
//!   sections), through `rundll32 setupapi.dll,InstallHinfSection`.
//! * The service is demand start. [`WindowsSensor::arm`] starts it with
//!   `sc start` and [`WindowsSensor::disarm`] stops it with `sc stop`, so
//!   the driver is loaded only while a protected game runs.
//! * Control and reports use three buffered IOCTLs on `\\.\<device>`; the
//!   device ACL only admits LocalSystem and Administrators.

#![allow(unsafe_code)]

use super::{Output, Sensor};
use std::fs::{File, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::process::Command;
use valkyr_driver_identity::Identity;
use valkyr_sensor_proto::access::{Armed, MAX_TRUSTED};
use valkyr_sensor_proto::batch::MAX_BATCH_LEN;
use valkyr_sensor_proto::command::{
    Command as SensorCommand, Session, Status, IOCTL_COMMAND, IOCTL_READ_BATCH, IOCTL_STATUS,
    MAX_COMMAND_LEN, STATUS_LEN,
};
use valkyr_tiers::SensorAvailability;

/// Most batches drained per poll.
const MAX_BATCHES_PER_POLL: usize = 16;

/// The KMDF driver backend.
pub struct WindowsSensor {
    id: Identity,
    dir: PathBuf,
    device: Option<File>,
}

impl WindowsSensor {
    /// Creates the backend for one studio identity and package directory.
    pub fn new(id: Identity, dir: PathBuf) -> Self {
        WindowsSensor {
            id,
            dir,
            device: None,
        }
    }

    fn inf(&self) -> PathBuf {
        self.dir.join(format!("{}.inf", self.id.service_name))
    }

    fn sc(&self, verb: &str) -> Result<i32, String> {
        let st = Command::new("sc.exe")
            .args([verb, &self.id.service_name])
            .stdout(std::process::Stdio::null())
            .status()
            .map_err(|e| format!("sc {verb}: {e}"))?;
        Ok(st.code().unwrap_or(-1))
    }

    fn hinf(&self, section: &str) -> Result<(), String> {
        let inf = self.inf();
        if !inf.is_file() {
            return Err(format!("sensor package not found: {}", inf.display()));
        }
        let arg = format!("{section} 132 {}", inf.display());
        let st = Command::new("rundll32.exe")
            .args(["setupapi.dll,InstallHinfSection", &arg])
            .status()
            .map_err(|e| format!("setupapi: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("setupapi {section} failed"))
        }
    }

    fn ioctl(&self, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, String> {
        let dev = self.device.as_ref().ok_or("sensor device is not open")?;
        let mut returned = 0u32;
        // SAFETY: the handle is a valid open device handle owned by `dev`
        // for the whole call; input and output point to live buffers of
        // the given lengths; no OVERLAPPED is used, so the call completes
        // before the buffers go out of scope.
        let ok = unsafe {
            windows_sys::Win32::System::IO::DeviceIoControl(
                dev.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
                code,
                input.as_ptr().cast(),
                input.len() as u32,
                output.as_mut_ptr().cast(),
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(format!(
                "sensor ioctl {code:#x}: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok((returned as usize).min(output.len()))
    }

    fn open(&mut self) -> Result<(), String> {
        let path = self.id.user_path();
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("open {path}: {e}"))?;
        self.device = Some(f);
        let mut buf = [0u8; STATUS_LEN];
        let n = self.ioctl(IOCTL_STATUS, &[], &mut buf)?;
        let st = Status::parse(&buf[..n]).map_err(|e| format!("sensor status: {e}"))?;
        if st.public_key != self.id.report_public_key {
            self.device = None;
            return Err("the loaded sensor does not carry the pinned report key".into());
        }
        Ok(())
    }
}

impl Sensor for WindowsSensor {
    fn name(&self) -> String {
        format!("{} {}", self.id.display_name, self.id.version_string())
    }

    fn availability(&mut self) -> SensorAvailability {
        match self.sc("query") {
            Ok(0) => SensorAvailability::Available,
            Ok(1060) => SensorAvailability::NotInstalled,
            Ok(code) => SensorAvailability::Failed(format!("service query returned {code}")),
            Err(e) => SensorAvailability::Failed(e),
        }
    }

    fn install(&mut self) -> Result<(), String> {
        self.hinf("DefaultInstall.NTamd64")
    }

    fn uninstall(&mut self) -> Result<(), String> {
        let _ = self.disarm();
        self.hinf("DefaultUninstall.NTamd64")
    }

    fn arm(
        &mut self,
        pid: u32,
        trusted: [u32; MAX_TRUSTED],
        session: Session,
    ) -> Result<(), String> {
        // 1056: already running.
        match self.sc("start")? {
            0 | 1056 => {}
            code => return Err(format!("could not start the sensor service ({code})")),
        }
        self.open()?;
        let cmd = SensorCommand::Arm {
            armed: Armed {
                protected_pid: pid,
                trusted,
            },
            session,
        };
        let mut buf = [0u8; MAX_COMMAND_LEN];
        let n = cmd.encode(&mut buf).map_err(|e| e.to_string())?;
        self.ioctl(IOCTL_COMMAND, &buf[..n], &mut [])?;
        Ok(())
    }

    fn disarm(&mut self) -> Result<(), String> {
        if self.device.is_some() {
            let mut buf = [0u8; MAX_COMMAND_LEN];
            let n = SensorCommand::Disarm
                .encode(&mut buf)
                .map_err(|e| e.to_string())?;
            let _ = self.ioctl(IOCTL_COMMAND, &buf[..n], &mut []);
            self.device = None;
        }
        // 1062: not started.
        match self.sc("stop")? {
            0 | 1062 | 1060 => Ok(()),
            code => Err(format!("could not stop the sensor service ({code})")),
        }
    }

    fn poll(&mut self) -> Result<Vec<Output>, String> {
        let mut out = Vec::new();
        if self.device.is_none() {
            return Ok(out);
        }
        for _ in 0..MAX_BATCHES_PER_POLL {
            let mut buf = vec![0u8; MAX_BATCH_LEN];
            let n = self.ioctl(IOCTL_READ_BATCH, &[], &mut buf)?;
            if n == 0 {
                break;
            }
            buf.truncate(n);
            // A batch with no records is a keep alive: stop draining.
            let empty = n >= 8 && buf[6] == 0 && buf[7] == 0;
            out.push(Output::SignedBatch(buf));
            if empty {
                break;
            }
        }
        Ok(out)
    }
}
