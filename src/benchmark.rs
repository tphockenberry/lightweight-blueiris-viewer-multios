use crate::decoder::{Job,Signature,decode};
use bytes::Bytes;
use std::{time::Instant,io::Cursor};
pub fn run()->Result<String,String>{
    let mut lines=String::from("Synthetic JPEG decode + resize benchmark\nStandard image backend vs scaled jpeg-decoder; no network or GPU upload.\n");
    for (w,h) in [(1280,720),(1920,1080),(3840,2160)]{
        let img=image::RgbImage::from_fn(w,h,|x,y|image::Rgb([(x%256)as u8,(y%256)as u8,((x+y)%256)as u8]));
        let mut jpeg=Cursor::new(Vec::new());image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg,85).encode_image(&img).map_err(|e|e.to_string())?;
        let data=Bytes::from(jpeg.into_inner());
        for scaled in [false,true]{
            let job=Job{id:"benchmark".into(),sig:Signature{generation:0,sequence:0,width:640,height:360,fill:false,scaled},data:data.clone(),raw:None};
            let warm=decode(&job).ok_or("JPEG benchmark warm-up failed.")?;
            if warm.size!=[640,360]{return Err("Unexpected benchmark output size.".into())}
            let mut times=Vec::new();
            for _ in 0..8{let t=Instant::now();let frame=decode(&job).ok_or("JPEG benchmark failed.")?;std::hint::black_box(frame);times.push(t.elapsed().as_secs_f64()*1000.);}
            times.sort_by(|a,b|a.total_cmp(b));let median=(times[3]+times[4])/2.;
            lines.push_str(&format!("{w}x{h} -> 640x360 | {:8} | median {:7.2} ms | {:.1} FPS (single worker)\n",if scaled{"scaled"}else{"standard"},median,1000./median.max(0.001)));
        }
    }
    Ok(lines)
}
#[cfg(test)]mod tests{#[test]#[ignore]fn jpeg_benchmark(){println!("{}",super::run().unwrap());}}
