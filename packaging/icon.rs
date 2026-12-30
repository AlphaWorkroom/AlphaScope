use resvg::{usvg,tiny_skia};
fn main(){
 let svg=std::fs::read("assets/red-microscope.svg").unwrap();
 let tree=usvg::Tree::from_data(&svg,&usvg::Options::default()).unwrap();
 let mut entries=vec![];let mut icns=vec![];
 for n in [16u32,20,24,32,40,48,64,96,128,256,512,1024]{
 let mut px=tiny_skia::Pixmap::new(n,n).unwrap();
 let k=n as f32/512.;
 resvg::render(&tree,tiny_skia::Transform::from_scale(k,k),&mut px.as_mut());
 let data=px.encode_png().unwrap();
 if n==256||n==512||n==48{std::fs::write(format!("assets/alphascope-{n}.png"),&data).unwrap();}
 if let Some(i)=[16,32,64,128,256,512,1024].iter().position(|v|*v==n){
 icns.extend_from_slice([b"icp4",b"icp5",b"icp6",b"ic07",b"ic08",b"ic09",b"ic10"][i]);icns.extend_from_slice(&(data.len() as u32+8).to_be_bytes());icns.extend_from_slice(&data);
 }
 if n<=256{entries.push((n as u8,data));}
 }
 let mut ico=vec![0,0,1,0,entries.len() as u8,0];
 let mut off=6+entries.len() as u32*16;
 for (n,d) in &entries{ico.extend([*n,*n,0,0,1,0,32,0]);ico.extend((d.len() as u32).to_le_bytes());ico.extend(off.to_le_bytes());off+=d.len() as u32;}
 for (_,d) in entries{ico.extend(d)}
 std::fs::write("assets/alphascope.ico",ico).unwrap();
 let mut file=b"icns".to_vec();file.extend((icns.len() as u32+8).to_be_bytes());file.extend(icns);std::fs::write("assets/alphascope.icns",file).unwrap();
}
