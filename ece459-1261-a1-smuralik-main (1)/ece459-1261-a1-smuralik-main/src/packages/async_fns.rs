use urlencoding::encode;

use curl::easy::{Easy2, Handler, WriteError};
use curl::multi::{Easy2Handle, Multi};
use std::collections::HashMap;
use std::time::Duration;
use std::str;
use std::sync::atomic::{AtomicI32, Ordering};

use crate::Packages;

struct Collector(Box<String>);
impl Handler for Collector {
    fn write(&mut self, data: &[u8]) -> Result<usize, WriteError> {
        (*self.0).push_str(str::from_utf8(&data.to_vec()).unwrap());
        Ok(data.len())
    }
}

const DEFAULT_SERVER : &str = "ece459.patricklam.ca:4590";
impl Drop for Packages {
    fn drop(&mut self) {
        self.execute()
    }
}

static EASYKEY_COUNTER: AtomicI32 = AtomicI32::new(0);

pub struct AsyncState {
    server : String,
    multi : Multi,
    handles : HashMap<i32, Easy2Handle<Collector>>,
    req_info : HashMap<i32, (String, String, String)>, // key -> (pkg, version, local_md5)
}

impl AsyncState {
    pub fn new() -> AsyncState {
        AsyncState {
            server : String::from(DEFAULT_SERVER),
            multi : Multi::new(),
            handles : HashMap::new(),
            req_info : HashMap::new(),
        }
    }
}

impl Packages {
    pub fn set_server(&mut self, new_server:&str) {
        self.async_state.server = String::from(new_server);
    }

    /// Retrieves the version number of pkg and calls enq_verify_with_version with that version number.
    pub fn enq_verify(&mut self, pkg:&str) {
        let version = self.get_available_debver(pkg);
        match version {
            None => { println!("Error: package {} not defined.", pkg); return },
            Some(v) => { 
                let vs = &v.to_string();
                self.enq_verify_with_version(pkg, vs); 
            }
        };
    }

    /// Enqueues a request for the provided version/package information. Stores any needed state to async_state so that execute() can handle the results and print out needed output.
    pub fn enq_verify_with_version(&mut self, pkg:&str, version:&str) {
       // let url = format!("TODO");
       // println!("queueing request {}", url);
       let local_md5 = match self.get_md5sum(pkg){
            Some(m) => m.to_string(),
            None => {
                println!("Error: package {} not defined.", pkg);
                return;
            }
       };

       let ver_encoded = encode(version);
       let url = format!("http://{}/rest/v1/checksums/{}/{}", self.async_state.server, pkg, ver_encoded);
       println!("queueing request {}", url);

       let collector = Collector(Box::new(String::new()));
       let mut easy = Easy2::new(collector);
       
       easy.url(&url).unwrap();
       easy.get(true).unwrap();
       let key = EASYKEY_COUNTER.fetch_add(1, Ordering::SeqCst);
       let mut handle = self.async_state.multi.add2(easy).unwrap();
       handle.set_token(key as usize).unwrap();// attaching token to key

       self.async_state.handles.insert(key, handle);
       self.async_state.req_info.insert(key, (pkg.to_string(), version.to_string(), local_md5));
    }

    /// Asks curl to perform all enqueued requests. For requests that succeed with response code 200, compares received MD5sum with local MD5sum (perhaps stored earlier). For requests that fail with 400+, prints error message.
    pub fn execute(&mut self) {
        // println!("verifying {}, matches: {:?}", pkg, same_md5sum);
        // println!("got error {} on request for package {} version {}", c, ..., ...
        if self.async_state.handles.is_empty() {
            return;
        }   

        loop{
            let running = self.async_state.multi.perform().unwrap();
            if running == 0 {
                break;
            }
            self.async_state.multi.wait(&mut [], Duration::from_millis(100)).unwrap();
        }

        let mut completed = Vec::new();
        self.async_state.multi.messages(|msg|{
            if let Ok(t) = msg.token() {
                completed.push(t as i32);
            }
        });

        for key in completed{
            let (pkg, version, local_md5) = match self.async_state.req_info.get(&key) {
                Some(x) => x.clone(),
                None => continue,
            };

            let handle = match self.async_state.handles.get_mut(&key) {
                Some(h) => h,
                None => continue,
            };

            let code = handle.response_code().unwrap_or(0);
            if code == 200 {
                let body = handle.get_ref().0.as_ref().trim().to_string();
                let same_md5sum = body == local_md5;

                println!("verifying {}, matches: {:?}", pkg, same_md5sum);   
            } else{
                println!("got error {} on request for package {} version {}", code, pkg, version);
            }
        }

        let keys: Vec <i32> = self.async_state.handles.keys().cloned().collect();
        for key in keys {
            if let Some(h) = self.async_state.handles.remove(&key) {
                let _ = self.async_state.multi.remove2(h);
            }
            self.async_state.req_info.remove(&key);
        }
    }
}
