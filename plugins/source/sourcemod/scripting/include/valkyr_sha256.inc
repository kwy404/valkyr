// SHA-256 and HMAC-SHA256 for SourcePawn. Bytes are one per cell. MIT OR Apache-2.0.
#if defined _valkyr_sha256_included
	#endinput
#endif
#define _valkyr_sha256_included

#define VK_ROTR(%0,%1) (((%0) >>> (%1)) | ((%0) << (32 - (%1))))

stock const int VK_K[64] = {
	0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
	0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
	0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
	0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
	0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
	0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
	0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
	0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
};

// msg holds len bytes (0..255 per cell). digest receives 32 bytes.
stock void VkSha256(const int[] msg, int len, int digest[32])
{
	int h[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
	int total = ((len + 9 + 63) / 64) * 64;
	int w[64];
	for (int off = 0; off < total; off += 64)
	{
		for (int i = 0; i < 16; i++)
		{
			int word = 0;
			for (int b = 0; b < 4; b++)
			{
				int pos = off + i * 4 + b;
				int byte;
				if (pos < len) byte = msg[pos] & 0xFF;
				else if (pos == len) byte = 0x80;
				else if (pos >= total - 4) byte = ((len * 8) >>> (8 * (total - 1 - pos))) & 0xFF;
				else byte = 0;
				word = (word << 8) | byte;
			}
			w[i] = word;
		}
		for (int i = 16; i < 64; i++)
		{
			int s0 = VK_ROTR(w[i - 15], 7) ^ VK_ROTR(w[i - 15], 18) ^ (w[i - 15] >>> 3);
			int s1 = VK_ROTR(w[i - 2], 17) ^ VK_ROTR(w[i - 2], 19) ^ (w[i - 2] >>> 10);
			w[i] = w[i - 16] + s0 + w[i - 7] + s1;
		}
		int a = h[0], b2 = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
		for (int i = 0; i < 64; i++)
		{
			int S1 = VK_ROTR(e, 6) ^ VK_ROTR(e, 11) ^ VK_ROTR(e, 25);
			int ch = (e & f) ^ ((~e) & g);
			int t1 = hh + S1 + ch + VK_K[i] + w[i];
			int S0 = VK_ROTR(a, 2) ^ VK_ROTR(a, 13) ^ VK_ROTR(a, 22);
			int maj = (a & b2) ^ (a & c) ^ (b2 & c);
			int t2 = S0 + maj;
			hh = g; g = f; f = e; e = d + t1; d = c; c = b2; b2 = a; a = t1 + t2;
		}
		h[0] += a; h[1] += b2; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
	}
	for (int i = 0; i < 8; i++)
	{
		digest[i * 4] = (h[i] >>> 24) & 0xFF;
		digest[i * 4 + 1] = (h[i] >>> 16) & 0xFF;
		digest[i * 4 + 2] = (h[i] >>> 8) & 0xFF;
		digest[i * 4 + 3] = h[i] & 0xFF;
	}
}

#define VK_HMAC_MAX 6144

// out receives 64 lowercase hex chars plus the terminator (size 65).
stock void VkHmacHex(const char[] key, const char[] msg, int len, char out[65])
{
	static int buf[64 + VK_HMAC_MAX + 32];
	int kb[64], inner[32], outer[32];
	int klen = strlen(key);
	if (len > VK_HMAC_MAX) len = VK_HMAC_MAX;
	if (klen > 64)
	{
		int ktmp[256], kd[32];
		for (int i = 0; i < klen && i < 256; i++) ktmp[i] = key[i] & 0xFF;
		VkSha256(ktmp, klen, kd);
		for (int i = 0; i < 32; i++) kb[i] = kd[i];
	}
	else
	{
		for (int i = 0; i < klen; i++) kb[i] = key[i] & 0xFF;
	}
	for (int i = 0; i < 64; i++) buf[i] = kb[i] ^ 0x36;
	for (int i = 0; i < len; i++) buf[64 + i] = msg[i] & 0xFF;
	VkSha256(buf, 64 + len, inner);
	for (int i = 0; i < 64; i++) buf[i] = kb[i] ^ 0x5c;
	for (int i = 0; i < 32; i++) buf[64 + i] = inner[i];
	VkSha256(buf, 96, outer);
	char digits[17] = "0123456789abcdef";
	for (int i = 0; i < 32; i++)
	{
		out[i * 2] = digits[(outer[i] >> 4) & 0xF];
		out[i * 2 + 1] = digits[outer[i] & 0xF];
	}
	out[64] = 0;
}
