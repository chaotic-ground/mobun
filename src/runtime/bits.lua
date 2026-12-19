-- Bitwise functions on 32-bit unsigned numbers, for Lua without bit32 or bit.
local function __mobun_bits(a, b, rule)
  a, b = a % 4294967296, b % 4294967296
  local result, bit = 0, 1
  for _ = 1, 32 do
    local x, y = a % 2, b % 2
    if rule(x + y) then
      result = result + bit
    end
    a, b, bit = (a - x) / 2, (b - y) / 2, bit * 2
  end
  return result
end
local function __mobun_band(a, b)
  return __mobun_bits(a, b, function(sum)
    return sum == 2
  end)
end
local function __mobun_bor(a, b)
  return __mobun_bits(a, b, function(sum)
    return sum > 0
  end)
end
local function __mobun_bxor(a, b)
  return __mobun_bits(a, b, function(sum)
    return sum == 1
  end)
end
local function __mobun_bnot(a)
  return 4294967295 - a % 4294967296
end
local function __mobun_lshift(a, n)
  if n >= 32 then
    return 0
  end
  return a % 4294967296 * 2 ^ n % 4294967296
end
local function __mobun_rshift(a, n)
  if n >= 32 then
    return 0
  end
  return math.floor(a % 4294967296 / 2 ^ n)
end
