// The light that falls on a matt wall, without any of its relief: the baked light, and what the moving
// lamps and the studio come to there. After `lowLighting` in `world/low-material.ts`.

// `bake` as the light map has it, in light; `facing`: how much of the sun gets there.
fn from_everywhere(normal: vec3f) -> vec3f {
    return (hemisphere(normal) * frame.share.z + frame.fill.rgb * frame.share.y * 0.25) / PI;
}

fn from_sun(normal: vec3f) -> vec3f {
    return frame.sun.rgb * frame.share.x / PI * max(dot(normal, frame.sun_dir.xyz), 0.0);
}

// The studio is neutral and bright: here only as bright as the spot is lit.
fn from_studio(bake: f32) -> f32 {
    return frame.range.w * frame.share.w * 0.45 * mix(0.05, 1.0, saturate(bake / 1.2));
}
