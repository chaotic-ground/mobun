local __mobun_log, __mobun_log10, __mobun_frexp = math.log, math.log10, math.frexp
local function __mobun_math_log(x, base)
  if base == nil then
    return __mobun_log(x)
  elseif base == 10 then
    return __mobun_log10(x)
  elseif base == 2 then
    -- Exact for powers of two, as Lua 5.2's log2 is.
    local mantissa, exponent = __mobun_frexp(x)
    if mantissa == 0.5 then
      return exponent - 1
    end
  end
  return __mobun_log(x) / __mobun_log(base)
end
