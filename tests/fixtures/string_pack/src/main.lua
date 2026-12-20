local function hex(s)
  return (string.gsub(s, ".", function(c)
    return string.format("%02x", string.byte(c))
  end))
end
local packed = string.pack("<i2 >I3 b s1 z !4 d", -2, 65536, 127, "ab", "cd", 1.5)
local a, b, c, d, e, f, next = string.unpack("<i2 >I3 b s1 z !4 d", packed)
local ok, err = pcall(string.pack, "i1", 128)
return table.concat({
  hex(packed),
  string.format("%d %d %d %s %s %g %d", a, b, c, d, e, f, next),
  hex(string.pack(">f", 0.1)),
  string.format("%.9g", (string.unpack("<f", string.pack("<f", 0.1)))),
  string.format("%d", (string.unpack("j", string.pack("j", -1)))),
  string.format("%d", string.packsize("!8 b d i4")),
  tostring(ok),
  string.match(err, "%((.*)%)"),
}, " ")
