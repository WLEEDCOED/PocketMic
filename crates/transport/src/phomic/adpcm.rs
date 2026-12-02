//! Phomic's legacy IMA-ADPCM fallback, with bounded 10 ms frames.
use pocketmic_audio::FRAME;
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
pub fn decode(bytes: &[u8]) -> Option<Box<[f32; FRAME]>> {
    let factor = match bytes.first()? {
        0xa1 => 2,
        0xa2 => 3,
        _ => return None,
    };
    if bytes.len() != 6 + FRAME / factor / 2 || bytes[5] > 88 {
        return None;
    }
    let mut predictor = i16::from_le_bytes([bytes[3], bytes[4]]) as i32;
    let mut index = bytes[5] as i32;
    let mut output = Box::new([0.0; FRAME]);
    let mut previous = predictor as f32 / 32768.0;
    for (position, code) in bytes[6..].iter().flat_map(|b| [b & 15, b >> 4]).enumerate() {
        let step = STEPS[index as usize];
        let mut delta = step >> 3;
        if code & 1 != 0 {
            delta += step >> 2;
        }
        if code & 2 != 0 {
            delta += step >> 1;
        }
        if code & 4 != 0 {
            delta += step;
        }
        predictor = (predictor + if code & 8 != 0 { -delta } else { delta }).clamp(-32768, 32767);
        index = (index + [-1, -1, -1, -1, 2, 4, 6, 8][(code & 7) as usize]).clamp(0, 88);
        let sample = predictor as f32 / 32768.0;
        for n in 0..factor {
            output[position * factor + n] =
                previous + (sample - previous) * (n + 1) as f32 / factor as f32;
        }
        previous = sample;
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_bad_index_and_accepts_exact_frame() {
        let mut data = vec![0; 126];
        data[0] = 0xa1;
        assert_eq!(super::decode(&data).unwrap().len(), 480);
        data[5] = 89;
        assert!(super::decode(&data).is_none());
    }
}
