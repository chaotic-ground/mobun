local __mobun_math_ldexp = math.ldexp or function(m, e)
  return m * 2.0 ^ e
end
