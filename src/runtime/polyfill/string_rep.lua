local __mobun_rep = string.rep
local function __mobun_string_rep(s, n, sep)
  if sep == nil or sep == "" or n <= 1 then
    return __mobun_rep(s, n)
  end
  return __mobun_rep(s .. sep, n - 1) .. s
end
