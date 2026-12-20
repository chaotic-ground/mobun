-- The `utf8` library of Lua 5.4, ported from lutf8lib.c.
-- Copyright (C) 1994-2025 Lua.org, PUC-Rio. MIT license: https://www.lua.org/license.html
-- `charpattern` uses `%z` for the zero byte, because Lua 5.1 patterns cannot hold one.
local __mobun_utf8
do
  local byte, char, format, concat = string.byte, string.char, string.format, table.concat
  local floor = math.floor
  local error, select, tonumber, tostring, type = error, select, tonumber, tostring, type
  -- Lua 5.2 keeps `unpack` only for compatibility; `table.unpack` replaces it.
  local unpack = unpack or table["unpack"]

  local MAXUNICODE = 0x10FFFF
  local MAXUTF = 0x7FFFFFFF
  local MSG_INVALID = "invalid UTF-8 code"
  -- Indexed by 1 + the count of continuation bytes: the smallest code point each may
  -- encode, and 2 ^ (5 * count) to shift the lead byte's bits by.
  local LIMITS = { math.huge, 0x80, 0x800, 0x10000, 0x200000, 0x4000000 }
  local LEAD_SHIFT = { 1, 0x20, 0x400, 0x8000, 0x100000, 0x2000000 }

  -- Raises a `bad argument` error at the caller of the library function that called this.
  local function argerror(n, name, message)
    error(format("bad argument #%d to '%s' (%s)", n, name, message), 3)
  end

  local function checkstring(s, n, name)
    local kind = type(s)
    if kind == "number" then
      return tostring(s)
    elseif kind ~= "string" then
      argerror(n, name, "string expected, got " .. kind)
    end
    return s
  end

  local function optinteger(v, n, name, default)
    if v == nil then
      return default
    end
    local number = tonumber(v)
    if number == nil then
      argerror(n, name, "number expected, got " .. type(v))
    elseif number % 1 ~= 0 then
      argerror(n, name, "number has no integer representation")
    end
    return number
  end

  local function posrelat(pos, len)
    if pos >= 0 then
      return pos
    elseif -pos > len then
      return 0
    end
    return len + pos + 1
  end

  local function iscont(s, i)
    local b = byte(s, i)
    return b ~= nil and b >= 0x80 and b < 0xC0
  end

  -- Decodes the sequence at `i`: its code point and where the next one starts, or nil.
  local function decode(s, i, strict)
    local c = byte(s, i)
    if c == nil then
      return nil
    elseif c < 0x80 then
      return c, i + 1
    end
    local res, count = 0, 0
    while c % 0x80 >= 0x40 do
      count = count + 1
      local cc = byte(s, i + count)
      if cc == nil or cc < 0x80 or cc >= 0xC0 then
        return nil
      end
      res = res * 0x40 + cc % 0x40
      c = c * 2 % 0x100
    end
    if count > 5 then
      return nil
    end
    res = res + c % 0x80 * LEAD_SHIFT[count + 1]
    if res > MAXUTF or res < LIMITS[count + 1] then
      return nil
    elseif strict and (res > MAXUNICODE or (res >= 0xD800 and res <= 0xDFFF)) then
      return nil
    end
    return res, i + count + 1
  end

  local function encode(x)
    if x < 0x80 then
      return char(x)
    end
    local tail = ""
    local mfb = 0x3F
    repeat
      tail = char(0x80 + x % 0x40) .. tail
      x = floor(x / 0x40)
      mfb = floor(mfb / 2)
    until x <= mfb
    return char(0x100 - 2 * (mfb + 1) + x) .. tail
  end

  local function len(s, i, j, lax)
    s = checkstring(s, 1, "utf8.len")
    local length = #s
    local posi = posrelat(optinteger(i, 2, "utf8.len", 1), length)
    local posj = posrelat(optinteger(j, 3, "utf8.len", -1), length)
    if posi < 1 or posi - 1 > length then
      argerror(2, "utf8.len", "initial position out of bounds")
    elseif posj > length then
      argerror(3, "utf8.len", "final position out of bounds")
    end
    local n = 0
    while posi <= posj do
      local _, nxt = decode(s, posi, not lax)
      if nxt == nil then
        return nil, posi
      end
      posi = nxt
      n = n + 1
    end
    return n
  end

  local function utf8char(...)
    local count = select("#", ...)
    local parts = {}
    for k = 1, count do
      local code = optinteger((select(k, ...)), k, "utf8.char", nil)
      if code == nil then
        argerror(k, "utf8.char", "number expected, got no value")
      elseif code < 0 or code > MAXUTF then
        argerror(k, "utf8.char", "value out of range")
      end
      parts[k] = encode(code)
    end
    return concat(parts)
  end

  local function codepoint(s, i, j, lax)
    s = checkstring(s, 1, "utf8.codepoint")
    local length = #s
    local posi = posrelat(optinteger(i, 2, "utf8.codepoint", 1), length)
    local pose = posrelat(optinteger(j, 3, "utf8.codepoint", posi), length)
    if posi < 1 then
      argerror(2, "utf8.codepoint", "out of bounds")
    elseif pose > length then
      argerror(3, "utf8.codepoint", "out of bounds")
    end
    local codes, n = {}, 0
    while posi <= pose do
      local code, nxt = decode(s, posi, not lax)
      if code == nil then
        error(MSG_INVALID, 2)
      end
      n = n + 1
      codes[n] = code
      posi = nxt
    end
    return unpack(codes, 1, n)
  end

  local function offset(s, n, i)
    s = checkstring(s, 1, "utf8.offset")
    local length = #s
    n = optinteger(n, 2, "utf8.offset", nil)
    if n == nil then
      argerror(2, "utf8.offset", "number expected, got no value")
    end
    local p = posrelat(optinteger(i, 3, "utf8.offset", n >= 0 and 1 or length + 1), length)
    if p < 1 or p - 1 > length then
      argerror(3, "utf8.offset", "position out of bounds")
    end
    if n == 0 then
      while p > 1 and iscont(s, p) do
        p = p - 1
      end
      return p
    end
    if iscont(s, p) then
      error("initial position is a continuation byte", 2)
    end
    if n < 0 then
      while n < 0 and p > 1 do
        repeat
          p = p - 1
        until not (p > 1 and iscont(s, p))
        n = n + 1
      end
    else
      n = n - 1
      while n > 0 and p <= length do
        repeat
          p = p + 1
        until not iscont(s, p)
        n = n - 1
      end
    end
    if n == 0 then
      return p
    end
    return nil
  end

  -- `n` is where the previous character starts, or 0 before the first.
  local function iterate(s, n, strict)
    s = checkstring(s, 1, "for iterator")
    local length = #s
    if n < length then
      while iscont(s, n + 1) do
        n = n + 1
      end
    end
    if n >= length then
      return nil
    end
    local code, nxt = decode(s, n + 1, strict)
    if code == nil or iscont(s, nxt) then
      error(MSG_INVALID, 3)
    end
    return n + 1, code
  end

  local function iterate_strict(s, n)
    return iterate(s, n, true)
  end

  local function iterate_lax(s, n)
    return iterate(s, n, false)
  end

  local function codes(s, lax)
    s = checkstring(s, 1, "utf8.codes")
    if iscont(s, 1) then
      argerror(1, "utf8.codes", MSG_INVALID)
    end
    return lax and iterate_lax or iterate_strict, s, 0
  end

  __mobun_utf8 = {
    char = utf8char,
    charpattern = "[%z\1-\127\194-\253][\128-\191]*",
    codes = codes,
    codepoint = codepoint,
    len = len,
    offset = offset,
  }
end
