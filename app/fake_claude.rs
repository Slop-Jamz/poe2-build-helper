use std::io::{Read,Write};use std::time::Duration;
fn main(){let mut i=String::new();std::io::stdin().read_to_string(&mut i).unwrap();
let a:Vec<String>=std::env::args().skip(1).collect();
std::fs::write("fake-seen.txt",format!("{:?}\ncwd {:?}\nimages {}\n{}",a,std::env::current_dir(),i.matches("image/jpeg").count(),&i[i.len().saturating_sub(9000)..])).unwrap();
let mut o=std::io::stdout();let mut p=|s:&str|{writeln!(o,"{s}").unwrap();o.flush().unwrap()};
p(r#"{"type":"system","subtype":"init","session_id":"11111111-1111-4111-8111-111111111111"}"#);
p(r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use","name":"WebSearch"}}}"#);
p(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"WebFetch","input":{"url":"https://poe2db.tw/us/Quivers","prompt":"p"}},{"type":"tool_use","id":"t2","name":"WebSearch","input":{"query":"poe2 1.0 quiver projectile levels"}}]}}"#);
p(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","is_error":true}]}}"#);
std::thread::sleep(Duration::from_millis(2500));
let t="**Buy a bow, but not yet.** Save to about 15 Divine first.\\n\\n| Filter | Min |\\n|---|---|\\n| DPS | 450 |\\n| Projectile levels | 3 |\\n\\n- [ ] Farm Breach in tier 8\\n- [ ] Recheck prices\\n\\nSort by DPS, highest first. Prices are estimates.\\n\\nRULE: Check open slots first.";
p(&format!(r#"{{"type":"stream_event","event":{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{t}"}}}}}}"#));
p(&format!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"{t}"}}"#));std::thread::sleep(Duration::from_millis(1500));std::fs::write("fake-ended.txt","closed by itself").unwrap();}
