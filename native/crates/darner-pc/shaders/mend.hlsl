// What lies on the ground but goes with the camera (a car's shadow, and the road that comes out from under the car) has the ground's movement, which
// carries it away: every generator draws a second, torn shadow behind the car. Where the two real pictures do not fit each other along the movement,
// and do at the same place of the screen, that place is taken as it is.
// PICTURE: over a generated picture (any generator's). Else: the movements themselves, before a library gets them that shows its pictures by itself.
// Compiled: dxc -T cs_6_0 -E main -O3 [-DPICTURE] -Fo mend_picture.dxil / mend_moves.dxil mend.hlsl
cbuffer Frame : register(b0) {
    // Of the pictures; what was drawn; the part of the movements' texture that is used; what makes pixels (of that part) of a movement.
    uint2 size, render, vectors_size;
    float2 scale;
    // The time between the picture before (0) and this one (1).
    float t;
    uint inverted;
};
Texture2D<float4> now : register(t0);
Texture2D<float4> before : register(t1);
Texture2D<float2> vectors : register(t2);
Texture2D<float> depth : register(t3);
#ifdef PICTURE
RWTexture2D<float4> into : register(u0);
#else
RWTexture2D<float2> into : register(u0);
#endif
SamplerState even : register(s0);

// Parts of the picture, to where it was in the picture before.
float2 moves(float2 uv) { return vectors.Load(int3(clamp(uv, 0, 0.99999) * float2(vectors_size), 0)) * scale / float2(vectors_size); }
float near(float2 uv) {
    float d = depth.Load(int3(clamp(uv, 0, 0.99999) * float2(render), 0));
    return inverted ? d : 1 - d;
}
float3 seen(Texture2D<float4> from, float2 uv) {
    float3 c = max(from.SampleLevel(even, uv, 0).rgb, 0);
    // (With more light than white has, too.)
    return c / max(1, max(c.r, max(c.g, c.b)));
}

// How far the pictures are from each other around two places. Light and dark as a whole count, not the grain of the ground.
float differs(float2 a, float2 b) {
    static const float2 AT[7] = { float2(0, 0), float2(5, 2), float2(1, 6), float2(-5, 4), float2(-5, -2), float2(-1, -6), float2(5, -4) };
    float3 all = 0;
    for (int i = 0; i < 7; i++)
        all += seen(before, a + AT[i] / float2(size)) - seen(now, b + AT[i] / float2(size));
    return dot(abs(all) / 7, float3(0.25, 0.5, 0.25));
}

// 0: as the movement says; 1: as the place of the screen says.
float stays(float2 uv, float2 moved, float at) {
    float2 a = uv + at * moved, b = uv - (1 - at) * moved;
    bool gone = any(a < 0) || any(a > 1) || any(b < 0) || any(b > 1);
    float still = differs(uv, uv);
    if (still > 0.25)
        return 0;
    float along = gone ? 0 : differs(a, b);
    return smoothstep(0.02, 0.05, along - 1.1 * still);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
#ifdef PICTURE
    if (any(id.xy >= size))
        return;
    float2 uv = (float2(id.xy) + 0.5) / float2(size);
    float2 moved = moves(uv);
    if (length(moved * float2(size)) < 3)
        return;
    float w = stays(uv, moved, t);
    if (w <= 0)
        return;
    // (Something before the ground that gets here by its own movement belongs here.)
    float mine = near(uv);
    float2 from[2] = { uv + t * moved, uv - (1 - t) * moved };
    for (int i = 0; i < 2; i++) {
        float2 its = moves(from[i]);
        float2 lands = from[i] + (i == 0 ? -t : 1 - t) * its;
        if (near(from[i]) > mine * 1.25 && length((lands - uv) * float2(size)) < 0.3 * length(moved * float2(size)))
            return;
    }
    float4 was = into[id.xy];
    float3 place = lerp(before.Load(int3(id.xy, 0)).rgb, now.Load(int3(id.xy, 0)).rgb, t);
    // (What the generator made well already stays: it has the ground's grain sharper.)
    float3 off = abs(was.rgb - place) / max(1, max(place.r, max(place.g, place.b)));
    w *= smoothstep(0.05, 0.12, max(off.r, max(off.g, off.b)));
    into[id.xy] = float4(lerp(was.rgb, place, w), was.a);
#else
    if (any(id.xy >= vectors_size))
        return;
    float2 uv = (float2(id.xy) + 0.5) / float2(vectors_size);
    float2 raw = vectors.Load(int3(id.xy, 0));
    float2 moved = moves(uv);
    // (Where something nearer was before, the ground has just come out: the libraries look for that themselves.)
    bool stay = length(moved * float2(size)) >= 3 && near(uv + moved) < near(uv) * 1.25 && stays(uv, moved, 1) > 0.5;
    into[id.xy] = stay ? 0 : raw;
#endif
}
