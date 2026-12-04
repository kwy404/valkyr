// SHA-256 and HMAC-SHA256 in Pawn (32 bit cells, unpacked byte arrays). Messages may contain zero bytes
// because the length is explicit. MIT OR Apache-2.0.
#if defined _valkyr_sha256_included
	#endinput
#endif
#define _valkyr_sha256_included

#define Vk_ROTR(%0,%1) (((%0) >>> (%1)) | ((%0) << (32 - (%1))))

static const Vk_K[64] = {
	0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
	0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
	0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
	0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
	0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
	0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
	0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
	0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
};

// digest receives 32 bytes (one per cell). msg has len bytes in the low 8 bits of each cell.
stock Vk_Sha256(const msg[], len, digest[32])
{
	new h[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
	new total = ((len + 9 + 63) / 64) * 64;
	new w[64];
	for (new off = 0; off < total; off += 64)
	{
		for (new i = 0; i < 16; i++)
		{
			new word = 0;
			for (new b = 0; b < 4; b++)
			{
				new pos = off + i * 4 + b;
				new byte;
				if (pos < len) byte = msg[pos] & 0xFF;
				else if (pos == len) byte = 0x80;
				else if (pos >= total - 4) byte = ((len * 8) >>> (8 * (total - 1 - pos))) & 0xFF;
				else byte = 0;
				word = (word << 8) | byte;
			}
			w[i] = word;
		}
		for (new i = 16; i < 64; i++)
		{
			new s0 = Vk_ROTR(w[i - 15], 7) ^ Vk_ROTR(w[i - 15], 18) ^ (w[i - 15] >>> 3);
			new s1 = Vk_ROTR(w[i - 2], 17) ^ Vk_ROTR(w[i - 2], 19) ^ (w[i - 2] >>> 10);
			w[i] = w[i - 16] + s0 + w[i - 7] + s1;
		}
		new a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
		for (new i = 0; i < 64; i++)
		{
			new S1 = Vk_ROTR(e, 6) ^ Vk_ROTR(e, 11) ^ Vk_ROTR(e, 25);
			new ch = (e & f) ^ ((~e) & g);
			new t1 = hh + S1 + ch + Vk_K[i] + w[i];
			new S0 = Vk_ROTR(a, 2) ^ Vk_ROTR(a, 13) ^ Vk_ROTR(a, 22);
			new maj = (a & b) ^ (a & c) ^ (b & c);
			new t2 = S0 + maj;
			hh = g; g = f; f = e; e = d + t1; d = c; c = b; b = a; a = t1 + t2;
		}
		h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
	}
	for (new i = 0; i < 8; i++)
	{
		digest[i * 4] = (h[i] >>> 24) & 0xFF;
		digest[i * 4 + 1] = (h[i] >>> 16) & 0xFF;
		digest[i * 4 + 2] = (h[i] >>> 8) & 0xFF;
		digest[i * 4 + 3] = h[i] & 0xFF;
	}
}

// Lowercase hex of 32 digest bytes into out[65].
stock Vk_Hex(const digest[32], out[65])
{
	static const digits[] = "0123456789abcdef";
	for (new i = 0; i < 32; i++)
	{
		out[i * 2] = digits[(digest[i] >> 4) & 0xF];
		out[i * 2 + 1] = digits[digest[i] & 0xF];
	}
	out[64] = 0;
}

#define VK_HMAC_MAX 4096

// HMAC-SHA256 of msg (len bytes) with a string key. out receives 65 chars of lowercase hex.
stock Vk_HmacHex(const key[], const msg[], len, out[65])
{
	new kb[64], buf[64 + VK_HMAC_MAX + 32], inner[32], outer[32];
	new klen = strlen(key);
	if (len > VK_HMAC_MAX) len = VK_HMAC_MAX;
	for (new i = 0; i < 64; i++) kb[i] = 0;
	if (klen > 64)
	{
		new kd[32];
		Vk_Sha256(key, klen, kd);
		for (new i = 0; i < 32; i++) kb[i] = kd[i];
	}
	else for (new i = 0; i < klen; i++) kb[i] = key[i] & 0xFF;
	for (new i = 0; i < 64; i++) buf[i] = kb[i] ^ 0x36;
	for (new i = 0; i < len; i++) buf[64 + i] = msg[i] & 0xFF;
	Vk_Sha256(buf, 64 + len, inner);
	for (new i = 0; i < 64; i++) buf[i] = kb[i] ^ 0x5c;
	for (new i = 0; i < 32; i++) buf[64 + i] = inner[i];
	Vk_Sha256(buf, 96, outer);
	Vk_Hex(outer, out);
}

// First 12 hex digits as a decimal string (a 48 bit id that fits exactly in a JSON double).
stock Vk_HexToDec(const hex[], count, out[24])
{
	new digs[20], n = 1;
	digs[0] = 0;
	for (new i = 0; i < count; i++)
	{
		new c = hex[i], v = (c >= 'a') ? (c - 'a' + 10) : (c - '0');
		new carry = v;
		for (new j = 0; j < n; j++)
		{
			new x = digs[j] * 16 + carry;
			digs[j] = x % 10;
			carry = x / 10;
		}
		while (carry > 0) { digs[n++] = carry % 10; carry /= 10; }
	}
	for (new j = 0; j < n; j++) out[j] = '0' + digs[n - 1 - j];
	out[n] = 0;
}
