// Flat walls of a map with water, which is as it always is. Comes after water.wgsl, wet.wgsl and flat.wgsl.

@fragment
fn wet(v: Out) -> @location(0) vec4f {
    let w = wetted(v.world);
    return vec4f(veiled(shaded(v, w.sun, w.ambient), v.world, w), 1.0);
}

// Over the water and never in it: its lamps go out, and from under the surface it is seen through it.
@fragment
fn above(v: Out) -> @location(0) vec4f {
    let c = shaded(v, vec3f(1.0), vec3f(lamps_at(v.world)));
    if water.now.z > 0.5 {
        return vec4f(overhead(v.world, c), 1.0);
    }
    return vec4f(fogged(c, v.world), 1.0);
}
