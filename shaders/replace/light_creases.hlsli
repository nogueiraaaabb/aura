#ifndef DARNER_LIGHT_CREASES_INCLUDED
#define DARNER_LIGHT_CREASES_INCLUDED

// For the program that gathers the indirect light over the frames (34fb51b8a0312e82), whose views these name as it does. AURA's own.
//
// Without rays nothing says that a sofa keeps the light of a room from the floor before it, or a body from the road it lies on: the light of the
// engine's probes comes everywhere alike, rooms look flat and hair in the shade is grey. The estimate that is put over the picture has a shade for
// creases (`raise` in estimate.hlsl), but with the rays of the probes answered it does not run. So the shade is taken here, of this frame's light before it goes into that of
// the frames before: taken of what was mixed, it would be taken again each frame.

/// The turn of the looks round pixel `pix`, from 0 to 1. Another one each frame, so that the frames before
/// even it out: with the same one for good the looks stood as a grain on floors and low walls.
static float looks_frame = 0.0f;
float looks_turn(int2 pix)
{
    return frac(52.9829189f * frac(dot(float2(pix), float2(0.06711056f, 0.00583715f))) + looks_frame);
}

/// How far what stands in the light may be off (metres), how much it takes, and the least that stays.
// (With a metre a person left his outline on the wall behind him, which the frames before kept for a while: a shadow that followed him.)
static const float CREASE_REACH = 0.4f;
static const float CREASE_TAKES = 3.0f;
static const float CREASE_LEAVES = 0.25f;
static const uint CREASE_LOOKS = 12u;

/// The share of the indirect light that comes to a point past what stands before it on the screen. Named as in `light_round`.
float light_open(int2 pix, int2 last, float3 N, float3 pos, float z, float3 ray, float3 right, float3 down, float2 toDepth)
{
    const float texels = min(CREASE_REACH / max(length(right) * z, 1e-6f), 96.0f);
    if (texels < 1.5f || z > 200.0f)
    {
        return 1.0f;
    }
    const float turn = 6.2831853f * looks_turn(pix);
    // (Out of the surface, towards the eye.)
    N = dot(N, pos) > 0.0f ? -N : N;
    float taken = 0.0f;
    [loop]
    for (uint i = 0u; i < CREASE_LOOKS; ++i)
    {
        float2 to;
        sincos((float)i * 2.399963f + turn, to.y, to.x);
        const int2 at = clamp(pix + int2(round(to * (sqrt(((float)i + 0.5f) / (float)CREASE_LOOKS) * texels))), int2(0, 0), last);
        const float depth = depthTex.Load(int3(at, 0)).x;
        // (The sky keeps nothing.)
        const float away = toDepth.x / ((toDepth.y + 1.0f) - depth);
        const float2 off = float2(at - pix);
        const float3 there = away * (ray + off.x * right + off.y * down) - pos;
        const float far = dot(there, there);
        // (What lies less than some eight degrees over the surface is the surface: its normal is that of its bumps.)
        const float over = dot(there, N) / sqrt(far + 1e-6f) - 0.15f - 0.002f * z / sqrt(far + 1e-6f);
        // (What stands loose before the wall, as a person does, is before it along the eye's own way: it took light in a rim round his head that went with
        // him. What a sofa or another wall keeps lies to the side.)
        const float straight = dot(there, pos);
        const float aside = 1.0f - straight * straight / (far * dot(pos, pos) + 1e-12f);
        taken += depth == 0.0f ? 0.0f : max(over, 0.0f) * saturate(1.0f - far / (CREASE_REACH * CREASE_REACH)) * smoothstep(0.2f, 0.6f, aside);
    }
    return max(1.0f - CREASE_TAKES * taken / (float)CREASE_LOOKS, CREASE_LEAVES);
}

/// How far (metres) what stands on the ground keeps the light from it, how much of it, and the least that stays.
static const float GROUND_REACH = 0.8f;
static const float GROUND_TAKES = 13.0f;
static const float GROUND_LEAVES = 0.12f;
static const uint GROUND_LOOKS = 16u;
/// So many more where one of them, or of those of the pixels beside, found something: a look takes much, and where a foot has just been there are no frames before to
/// even them out. His shade was a chequer behind each step.
static const uint GROUND_MORE = 48u;

/// The share of the light that comes to a piece of ground past who stands on it. `light_open` leaves out what stands loose before a surface, as it must for
/// the wall behind a person; on the ground that is his own feet and the car, which looked cut out and stuck on. Here the looks go through the air over the ground, in metres
/// of the world, and only what faces up is asked, so no wall gets an outline.
float light_grounded(int2 pix, int2 last, float3 N, float3 pos, float z, float3 ray, float3 right, float3 down, float2 toDepth)
{
    const float up = z > 80.0f || dot(N, pos) >= 0.0f ? 0.0f : smoothstep(0.6f, 0.85f, N.z);
    float3 ahead = normalize(cross(right, down));
    ahead = dot(ahead, ray) < 0.0f ? -ahead : ahead;
    const float along = dot(ahead, ray);
    const float2 per = 1.0f / float2(dot(right, right), dot(down, down));
    const float turn = looks_turn(pix);
    float taken = 0.0f, all = 1e-3f;
    [loop]
    for (uint more = 0u; more < 2u; ++more)
    {
        // (All four of a quad ask, whatever they are.)
        const float found_here = up > 0.0f ? taken : 0.0f;
        const float beside = found_here + QuadReadAcrossX(found_here) + QuadReadAcrossY(found_here) + QuadReadAcrossDiagonal(found_here);
        const uint count = up <= 0.0f || (more == 1u && beside <= 0.0f) ? 0u : more == 0u ? GROUND_LOOKS : GROUND_MORE;
        const uint first = more == 0u ? 0u : GROUND_LOOKS;
        [loop]
        for (uint i = first; i < first + count; ++i)
        {
            const float part = ((float)(i - first) + turn) / (float)count;
            float2 to;
            sincos(6.2831853f * frac((float)i * 0.61803399f + turn), to.y, to.x);
            const float rise = 0.15f + 0.95f * frac((float)i * 0.38196601f + 0.5f * turn);
            const float3 at = pos + float3(0.0f, 0.0f, 0.015f) + normalize(float3(to, rise)) * (GROUND_REACH * (0.04f + 0.96f * part * part));
            const float there = dot(at, ahead) / along;
            const float3 off = at / max(there, 1e-3f) - ray;
            const int2 texel = pix + int2(round(float2(dot(off, right), dot(off, down)) * per));
            if (there < 0.1f || any(texel < 0) || any(texel > last))
            {
                continue;
            }
            const float weight = 1.0f - 0.5f * part;
            all += weight;
            const float depth = depthTex.Load(int3(texel, 0)).x;
            const float away = toDepth.x / ((toDepth.y + 1.0f) - depth);
            const float2 moved = float2(texel - pix);
            const float3 found = away * (ray + moved.x * right + moved.y * down) - pos;
            // (Before this place of the air as seen from the eye, over the ground, and not far before all of it.)
            const bool hides = depth != 0.0f && there - away > 0.01f + 0.002f * z && found.z > 0.02f + 0.002f * z;
            taken += hides ? weight * saturate(1.5f - dot(found, found) / (GROUND_REACH * GROUND_REACH)) : 0.0f;
        }
    }
    return lerp(1.0f, max(exp(-GROUND_TAKES * taken / all), GROUND_LEAVES), up);
}

/// How far the light of the frames before may be off this frame's round the point: a share of it, and so many times what its mean may be off by chance.
static const float FOLLOWS_SHARE = 0.15f;
static const float FOLLOWS_CHANCE = 2.0f;

/// The light of the frames before (`was`, pressed), brought near this frame's on the same surface (nine points of its plane, each of another probe; `open`: what creases leave).
///
/// Without rays the light of a room comes from what the screen shows, and changes when the view turns. What a person hid a moment ago has this frame's light
/// at once, and the wall beside it kept that of up to 32 frames before: at 17 frames a second his outline stood there for two seconds and went with the view.
float3 light_follows(int2 pix, int2 last, uint kind, float3 N, float3 pos, float z, float3 ray, float3 right, float3 down, float2 toDepth, float3 own,
    float exposure, float open, float3 was)
{
    float4 sum = float4(own, 1.0f);
    float3 squares = own * own;
    [loop]
    for (int i = 0; i < 9; ++i)
    {
        // (The engine's probes stand 16 texels apart. Nine points round one of them had all the same few rays: what those found more in this frame than in
        // the last looked like another light, and walls had patches that changed with every frame.)
        int2 off = 17 * (int2(i % 3, i / 3) - 1);
        off = select(or(pix + off < 0, pix + off > last), -off, off);
        const int2 at = pix + off;
        if (all(off == 0) || any(at < 0) || any(at > last))
        {
            continue;
        }
        const float depth = depthTex.Load(int3(at, 0)).x;
        const uint flags = gbufMatTex.Load(int3(at, 0)).y;
        const uint low = flags & 7u;
        const uint its = (low & 3u) == 1u ? 1u : low == 2u ? 2u : (low == 3u || (flags & 64u) != 0u) ? 3u : 0u;
        if (depth == 0.0f || its != kind)
        {
            continue;
        }
        const float3 there = (toDepth.x / ((toDepth.y + 1.0f) - depth)) * (ray + (float)off.x * right + (float)off.y * down);
        const uint3 n8 = uint3(255.0f * gbufNormTex.Load(int3(at, 0)).xyz);
        const uint n24 = n8.x | (n8.y << 8u) | (n8.z << 16u);
        const float alike = dot(N, decode_oct(mad(0.000488400517f, float2(n24 & 4095u, (n24 >> 12u) & 4095u), -1.0f)));
        // (As `light_round` has it.)
        const float w = (1.0f - saturate(50.0f / max(z, 1e-5f) * abs(dot(N, there - pos)))) * saturate(4.0f * alike - 2.0f);
        if (w > 0.0f)
        {
            const float3 light = light_pressed(max(curDiffTex.Load(int3(at, 0)).xyz * exposure, 0.0f));
            sum += w * float4(light, 1.0f);
            squares += w * light * light;
        }
    }
    // (Of fewer the mean says little: a thing of a few pixels keeps what it has.)
    if (sum.w < 5.0f)
    {
        return was;
    }
    float3 mean = sum.xyz / sum.w;
    const float3 chance = sqrt(max(squares / sum.w - mean * mean, 0.0f) / sum.w);
    const float3 room = FOLLOWS_CHANCE * chance + FOLLOWS_SHARE * mean + 1e-4f;
    // (`open` is of a few looks, others each frame: what it may be off by is room as well.)
    const float2 looks = float2(max(open - 0.5f * (1.0f - open), 0.0f), min(open + 0.5f * (1.0f - open), 1.0f));
    return clamp(was, light_pressed(light_released(max(mean - room, 0.0f)) * looks.x), light_pressed(light_released(mean + room) * looks.y));
}

/// What a surface that is no mirror reflects, evened out by the pixels round it on the same plane: each has one ray, and one that found a window stood as a white
/// speck on the floor under a sofa. (Pressed: a speck counts as a bright one, not as a hundred.)
float3 gloss_calm(int2 pix, int2 last, float3 N, float3 pos, float z, float3 ray, float3 right, float3 down, float2 toDepth, float3 own, float exposure, float rough)
{
    const float even = 0.85f * smoothstep(0.1f, 0.3f, rough);
    if (even <= 0.0f)
    {
        return own;
    }
    const float turn = 6.2831853f * looks_turn(pix);
    float4 sum = 0.0f;
    [loop]
    for (uint i = 0u; i < 12u; ++i)
    {
        float2 to;
        sincos((float)i * 2.399963f + turn, to.y, to.x);
        const int2 off = int2(round(to * (1.0f + 6.0f * sqrt(((float)i + 0.5f) / 12.0f))));
        const int2 at = pix + off;
        if (any(at < 0) || any(at > last))
        {
            continue;
        }
        const float depth = depthTex.Load(int3(at, 0)).x;
        const float3 there = (toDepth.x / ((toDepth.y + 1.0f) - depth)) * (ray + (float)off.x * right + (float)off.y * down);
        const float w = depth == 0.0f ? 0.0f : 1.0f - saturate(50.0f / max(z, 1e-5f) * abs(dot(N, there - pos)));
        sum += w * float4(light_pressed(max(curSpecTex.Load(int3(at, 0)).xyz * exposure, 0.0f)), 1.0f);
    }
    return sum.w < 3.0f ? own : light_released(lerp(light_pressed(own), sum.xyz / sum.w, even));
}

#endif
