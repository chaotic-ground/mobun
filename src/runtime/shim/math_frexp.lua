local __mobun_math_frexp = math.frexp
  or function(x)
    if x == 0 or x ~= x or x == math.huge or x == -math.huge then
      return x, 0
    end
    local e = math.floor(math.log(math.abs(x)) / math.log(2)) + 1
    local m = x / 2.0 ^ e
    if math.abs(m) >= 1 then
      m, e = m / 2, e + 1
    elseif math.abs(m) < 0.5 then
      m, e = m * 2, e - 1
    end
    return m, e
  end
