// Flat walls of a map without water.

@fragment
fn plain(v: Out) -> @location(0) vec4f {
    return vec4f(fogged(shaded(v, vec3f(1.0), vec3f(1.0)), v.world), 1.0);
}
