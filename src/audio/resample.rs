pub fn resample_linear<'a>(
    input: &'a [f32],
    in_rate: u32,
    out_rate: u32,
    output: &'a mut Vec<f32>,
) -> &'a [f32] {
    if in_rate == out_rate {
        return input;
    }

    output.clear();
    let ratio = in_rate as f32 / out_rate as f32;
    if in_rate > out_rate {
        let factor = (in_rate / out_rate) as usize;
        if factor > 1 && input.len() >= factor {
            let inv_factor = 1.0_f32 / factor as f32;
            let filtered_len = input.len() - factor + 1;
            let actual_out_len = (filtered_len as f32 / ratio).ceil() as usize;
            output.reserve(actual_out_len);
            for i in 0..actual_out_len {
                let in_pos = i as f32 * ratio;
                let idx = in_pos as usize;
                let frac = in_pos - idx as f32;

                if idx + 1 < filtered_len {
                    let s0: f32 = input[idx..idx + factor].iter().sum::<f32>() * inv_factor;
                    let s1: f32 = input[idx + 1..idx + 1 + factor].iter().sum::<f32>() * inv_factor;
                    output.push(s0 * (1.0 - frac) + s1 * frac);
                } else if idx < filtered_len {
                    let s0: f32 = input[idx..idx + factor].iter().sum::<f32>() * inv_factor;
                    output.push(s0);
                }
            }
            return output;
        }
    }

    let out_len = (input.len() as f32 / ratio).ceil() as usize;
    output.reserve(out_len);
    for i in 0..out_len {
        let in_pos = i as f32 * ratio;
        let idx = in_pos as usize;
        let frac = in_pos - idx as f32;
        if idx + 1 < input.len() {
            output.push(input[idx] * (1.0 - frac) + input[idx + 1] * frac);
        } else if idx < input.len() {
            output.push(input[idx]);
        }
    }
    output
}
