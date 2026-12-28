use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
};

pub type PdhQueryHandle = isize;
pub type PdhCounterHandle = isize;

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct PdhQuery {
    query: PdhQueryHandle,
    primed: bool,
}

unsafe impl Send for PdhQuery {}

impl PdhQuery {
    pub fn new() -> Option<Self> {
        let mut query: PdhQueryHandle = 0;
        let rc = unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) };
        if rc != 0 {
            return None;
        }
        Some(Self {
            query,
            primed: false,
        })
    }

    pub fn add_english_counter(&self, path: &str) -> Option<PdhCounterHandle> {
        let wide = to_wide_null(path);
        let mut counter: PdhCounterHandle = 0;
        let rc = unsafe { PdhAddEnglishCounterW(self.query, wide.as_ptr(), 0, &mut counter) };
        if rc != 0 {
            return None;
        }
        Some(counter)
    }

    /// Collects query data. Returns `true` when formatted rate counters have at least two samples.
    pub fn collect(&mut self) -> bool {
        let rc = unsafe { PdhCollectQueryData(self.query) };
        if rc != 0 {
            return false;
        }
        if !self.primed {
            self.primed = true;
            return false;
        }
        true
    }

    pub fn collect_single(&mut self) -> bool {
        let rc = unsafe { PdhCollectQueryData(self.query) };
        rc == 0
    }

    pub fn read_double(&self, counter: PdhCounterHandle) -> Option<f64> {
        let mut val: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
        let rc = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut val) };
        if rc != 0 || val.CStatus != 0 {
            return None;
        }
        let v = unsafe { val.Anonymous.doubleValue };
        if v.is_finite() {
            Some(v)
        } else {
            None
        }
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
