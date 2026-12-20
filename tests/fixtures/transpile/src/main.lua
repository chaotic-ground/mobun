local unit <const> = 10
local values = {
  7 // 2,
  -7 // 2,
  12 & 10,
  12 | 3,
  12 ~ 10,
  1 << 4,
  256 >> 4,
  ~0 & 255,
}
local out = {}
for i = 1, #values do
  out[i] = string.format("%d", values[i])
end
for i = 1, 6 do
  if i % 2 == 0 then
    goto continue
  end
  if i > 4 then
    break
  end
  out[#out + 1] = i
  ::continue::
end
return table.concat(out, " ") .. " " .. unit .. " \x41\z
  B\u{e9}"
