use crate::config::{Config,server_url};
use serde::{Deserialize,Serialize};
use zeroize::Zeroizing;
const SERVICE: &str = "Lightweight Blue Iris Viewer";
const ACCOUNT: &str = "saved-connection";
#[derive(Serialize,Deserialize)]
struct Payload { url: String, username: String, password: String }
fn entry() -> Result<keyring::Entry,keyring::Error> { keyring::Entry::new(SERVICE,ACCOUNT) }
#[cfg(windows)]
fn legacy_entry() -> Result<keyring::Entry,keyring::Error> {
    keyring::Entry::new_with_target(SERVICE,SERVICE,ACCOUNT)
}
fn match_payload(config: &Config, raw: &str) -> Option<Zeroizing<String>> {
    let mut p: Payload = serde_json::from_str(raw).ok()?;
    let result = if p.url == server_url(&config.url).ok()?.as_str() && p.username == config.username {
        Some(Zeroizing::new(std::mem::take(&mut p.password)))
    } else { None };
    use zeroize::Zeroize;
    p.password.zeroize();
    result
}
pub fn load(c: &Config) -> Result<Option<Zeroizing<String>>,String> {
    if !c.remember_credentials || c.url.is_empty() { return Ok(None); }
    let found = match entry().and_then(|e|e.get_password()) {
        Ok(raw) => match_payload(c, &Zeroizing::new(raw)),
        Err(keyring::Error::NoEntry) => None,
        Err(_) => return Err("OS credential store unavailable.".into()),
    };
    #[cfg(windows)]
    if found.is_none() {
        if let Ok(raw) = legacy_entry().and_then(|e|e.get_password()) {
            return Ok(match_payload(c,&Zeroizing::new(raw)));
        }
    }
    Ok(found)
}
pub fn save(c: &Config,password: &str) -> Result<(),String> {
    let mut p = Payload { url: server_url(&c.url)?.to_string(), username: c.username.clone(), password: password.into() };
    let raw = Zeroizing::new(serde_json::to_string(&p).map_err(|_|"Credential encoding failed.")?);
    use zeroize::Zeroize;
    p.password.zeroize();
    entry().and_then(|e|e.set_password(&raw)).map_err(|_|"OS credential store unavailable; password not saved.".into())
}
pub fn forget() -> Result<(),String> {
    fn remove(e: Result<keyring::Entry,keyring::Error>) -> Result<(),String> {
        match e.and_then(|e|e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Could not remove saved credential; remove it in your OS credential manager.".into()),
        }
    }
    let result = remove(entry());
    #[cfg(windows)]
    { let old = remove(legacy_entry()); result?; old?; return Ok(()); }
    #[cfg(not(windows))]
    result
}
fn profile_account(profile:&crate::servers::Profile,c:&Config)->Result<String,String>{
    let url=server_url(&c.url)?.to_string();
    // URL and account binding prevents an old in-flight write affecting another endpoint.
    let identity=serde_json::to_string(&(&profile.id,url,&c.username)).map_err(|_|"Credential identity encoding failed.")?;
    Ok(format!("server-{}-{:x}",profile.id,md5::compute(identity.as_bytes())))
}
pub fn profile_load(profile:&crate::servers::Profile,base:&Config)->Result<Option<Zeroizing<String>>,String>{
    if !profile.remember{return Ok(None)}
    let c=profile.config(base);
    let entry=keyring::Entry::new(SERVICE,&profile_account(profile,&c)?).map_err(|_|"OS credential store unavailable.")?;
    match entry.get_password(){Ok(raw)=>Ok(match_payload(&c,&Zeroizing::new(raw))),Err(keyring::Error::NoEntry)=>Ok(None),Err(_)=>Err("OS credential store unavailable.".into())}
}
pub fn profile_save(profile:&crate::servers::Profile,base:&Config,password:&str)->Result<(),String>{
    let c=profile.config(base);
    let mut p=Payload{url:server_url(&c.url)?.to_string(),username:c.username,password:password.into()};
    let raw=Zeroizing::new(serde_json::to_string(&p).map_err(|_|"Credential encoding failed.")?);
    use zeroize::Zeroize;p.password.zeroize();
    keyring::Entry::new(SERVICE,&profile_account(profile,&profile.config(base))?).and_then(|e|e.set_password(&raw)).map_err(|_|"OS credential store unavailable.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn match_legacy_json() {
        let mut c = Config::default(); c.url="https://example.test/bi".into(); c.username="u".into();
        let raw=r#"{"url":"https://example.test/bi/","username":"u","password":"secret"}"#;
        assert_eq!(match_payload(&c,raw).unwrap().as_str(),"secret");
        c.username="other".into(); assert!(match_payload(&c,raw).is_none());
        assert!(match_payload(&c,"invalid").is_none());
    }
}
