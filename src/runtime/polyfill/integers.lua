-- Lua 5.3 integer functions, approximated with whole-number floats up to 2^53.
local __mobun_integer_floor = math.floor
local __mobun_math_maxinteger = 9007199254740991
local __mobun_math_mininteger = -9007199254740992
local function __mobun_math_type(x)
  if type(x) ~= "number" then
    return nil
  end
  if
    x == __mobun_integer_floor(x)
    and x >= __mobun_math_mininteger
    and x <= __mobun_math_maxinteger
  then
    return "integer"
  end
  return "float"
end
local function __mobun_math_tointeger(x)
  if __mobun_math_type(x) == "integer" then
    return x
  end
  return nil
end
local function __mobun_math_ult(m, n)
  if (m < 0) == (n < 0) then
    return m < n
  end
  return m >= 0
end
