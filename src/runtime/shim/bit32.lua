-- Lua 5.2's bit32 on 32-bit unsigned numbers, for runtimes that dropped it.
local __mobun_bit32 = bit32
if __mobun_bit32 == nil then
  local floor = math.floor
  local modulus = 4294967296
  local function norm(x)
    return floor(x) % modulus
  end
  local function bits(a, b, rule)
    a, b = norm(a), norm(b)
    local result, bit = 0, 1
    for _ = 1, 32 do
      local x, y = a % 2, b % 2
      if rule(x + y) then
        result = result + bit
      end
      a, b, bit = (a - x) / 2, (b - y) / 2, bit * 2
    end
    return floor(result)
  end
  local function fold(initial, rule, ...)
    local result = initial
    for i = 1, select("#", ...) do
      result = bits(result, (select(i, ...)), rule)
    end
    return result
  end
  local function both(sum)
    return sum == 2
  end
  local function either(sum)
    return sum > 0
  end
  local function one(sum)
    return sum == 1
  end
  local lib = {}
  function lib.band(...)
    return fold(modulus - 1, both, ...)
  end
  function lib.bor(...)
    return fold(0, either, ...)
  end
  function lib.bxor(...)
    return fold(0, one, ...)
  end
  function lib.btest(...)
    return lib.band(...) ~= 0
  end
  function lib.bnot(x)
    return modulus - 1 - norm(x)
  end
  function lib.lshift(x, disp)
    if disp < 0 then
      return lib.rshift(x, -disp)
    elseif disp >= 32 then
      return 0
    end
    return floor(norm(x) * 2 ^ disp % modulus)
  end
  function lib.rshift(x, disp)
    if disp < 0 then
      return lib.lshift(x, -disp)
    elseif disp >= 32 then
      return 0
    end
    return floor(norm(x) / 2 ^ disp)
  end
  function lib.arshift(x, disp)
    x = norm(x)
    if disp <= 0 or x < 2 ^ 31 then
      return lib.rshift(x, disp)
    elseif disp >= 32 then
      return modulus - 1
    end
    return floor(lib.rshift(x, disp) + modulus - 2 ^ (32 - disp))
  end
  function lib.lrotate(x, disp)
    disp = floor(disp) % 32
    return floor((lib.lshift(x, disp) + lib.rshift(x, 32 - disp)) % modulus)
  end
  function lib.rrotate(x, disp)
    return lib.lrotate(x, -disp)
  end
  local function check_field(field, width)
    width = width or 1
    if field < 0 or width <= 0 or field + width > 32 then
      error("trying to access non-existent bits", 3)
    end
    return width
  end
  function lib.extract(n, field, width)
    width = check_field(field, width)
    return floor(norm(n) / 2 ^ field % 2 ^ width)
  end
  function lib.replace(n, v, field, width)
    width = check_field(field, width)
    n = norm(n)
    local old = floor(n / 2 ^ field % 2 ^ width)
    return floor(n + (norm(v) % 2 ^ width - old) * 2 ^ field)
  end
  __mobun_bit32 = lib
end
