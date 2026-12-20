return table.concat({
  bit32.band(12, 10),
  bit32.bxor(5, 3),
  bit32.lshift(1, 4),
  bit32.arshift(0x80000000, 4) - 0xF0000000,
  bit32.extract(0xF0, 4, 4),
  bit32.replace(0, 5, 8, 4),
  bit32.lrotate(1, 33),
}, " ")
