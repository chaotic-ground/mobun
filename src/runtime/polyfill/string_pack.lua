-- string.pack, string.unpack and string.packsize of Lua 5.4, after lstrlib.c (MIT, Lua.org, PUC-Rio).
-- Sizes are those of 64-bit Linux, and integers past 2^53 lose precision as the host's numbers do.
local __mobun_string_pack, __mobun_string_unpack, __mobun_string_packsize
do
  local byte, char, find, format = string.byte, string.char, string.find, string.format
  local rep, sub = string.rep, string.sub
  local floor, frexp, ldexp, huge = math.floor, math.frexp, math.ldexp, math.huge
  local concat, error, select, tonumber, tostring, type =
    table.concat, error, select, tonumber, tostring, type
  -- selene: allow(incorrect_standard_library_use)
  local unpack = table.unpack or unpack

  local NATIVE_ALIGN, MAX_INT_SIZE, INT_SIZE = 8, 16, 8
  local SIZES =
    { b = 1, B = 1, h = 2, H = 2, l = 8, L = 8, j = 8, J = 8, T = 8, f = 4, n = 8, d = 8 }
  local KINDS = {
    b = "int",
    B = "uint",
    h = "int",
    H = "uint",
    l = "int",
    L = "uint",
    j = "int",
    J = "uint",
    T = "uint",
    i = "int",
    I = "uint",
    f = "float",
    n = "double",
    d = "double",
    s = "string",
    c = "char",
    z = "zstr",
    x = "padding",
    X = "align",
  }

  local function argerror(level, arg, name, message)
    error(format("bad argument #%d to '%s' (%s)", arg, name, message), level + 1)
  end

  local function checkformat(fmt, name)
    local kind = type(fmt)
    if kind == "number" then
      return tostring(fmt)
    elseif kind ~= "string" then
      argerror(3, 1, name, "string expected, got " .. kind)
    end
    return fmt
  end

  -- Reads the digits at `i` of `fmt`, if any, and the index after them.
  local function number(fmt, i)
    local first, last = find(fmt, "^%d+", i)
    if first == nil then
      return nil, i
    end
    return tonumber(sub(fmt, first, last)), last + 1
  end

  local function limit(fmt, i, default)
    local size, after = number(fmt, i)
    size = size or default
    if size > MAX_INT_SIZE or size <= 0 then
      error(format("integral size (%d) out of limits [1,%d]", size, MAX_INT_SIZE), 5)
    end
    return size, after
  end

  -- Reads one option at `i`: its kind, size and index after it, updating the header `h`.
  local function option(h, fmt, i)
    local letter = sub(fmt, i, i)
    i = i + 1
    local kind, size = KINDS[letter], SIZES[letter] or 0
    if letter == "i" or letter == "I" then
      size, i = limit(fmt, i, 4)
    elseif letter == "s" then
      size, i = limit(fmt, i, 8)
    elseif letter == "c" then
      size, i = number(fmt, i)
      if size == nil then
        error("missing size for format option 'c'", 4)
      end
    elseif letter == "x" then
      size = 1
    elseif letter == "<" or letter == "=" then
      h.little = true
    elseif letter == ">" then
      h.little = false
    elseif letter == "!" then
      h.maxalign, i = limit(fmt, i, NATIVE_ALIGN)
    elseif kind == nil and letter ~= " " then
      error(format("invalid format option '%s'", letter), 4)
    end
    return kind, size, i
  end

  -- Like `option`, and also how many bytes align the option at offset `total`.
  local function details(h, fmt, i, total)
    local kind, size
    kind, size, i = option(h, fmt, i)
    local align = size
    if kind == "align" then
      -- The option after `X` gives the alignment and is otherwise ignored.
      local next_kind
      if i <= #fmt then
        next_kind, align, i = option(h, fmt, i)
      end
      if next_kind == nil or next_kind == "char" or align == 0 then
        argerror(3, 1, h.name, "invalid next option for option 'X'")
      end
    end
    if align <= 1 or kind == "char" then
      return kind, size, i, 0
    end
    if align > h.maxalign then
      align = h.maxalign
    end
    local power = 1
    while power < align do
      power = power * 2
    end
    if power ~= align then
      argerror(3, 1, h.name, "format asks for alignment not power of 2")
    end
    return kind, size, i, (align - total % align) % align
  end

  local function header(name)
    return { little = true, maxalign = 1, name = name }
  end

  -- Appends `n` as `size` bytes; floored division gives two's complement for negatives.
  -- Bytes past the eighth extend the sign only for a signed option, as in Lua 5.4.
  local function packint(parts, n, little, size, signed)
    local bytes = {}
    local fill = signed and n < 0 and 255 or 0
    for k = 1, size do
      local b = fill
      if k <= INT_SIZE then
        b = n % 256
        n = (n - b) / 256
      end
      bytes[little and k or size + 1 - k] = b
    end
    parts[#parts + 1] = char(unpack(bytes))
  end

  local function round_even(x)
    local r = floor(x)
    local rest = x - r
    if rest > 0.5 or rest == 0.5 and r % 2 == 1 then
      r = r + 1
    end
    return r
  end

  -- The IEEE 754 bits of `x` with `exponent_bits` and `mantissa_bits`, as sign, exponent
  -- field and mantissa field; a mantissa that rounds up carries into the exponent.
  local function ieee(x, exponent_bits, mantissa_bits)
    local sign = 0
    if x < 0 or x == 0 and 1 / x < 0 then
      sign, x = 1, -x
    end
    local max_field = 2 ^ exponent_bits - 1
    local bias = (max_field - 1) / 2
    if x ~= x then
      return sign, max_field, 2 ^ (mantissa_bits - 1)
    elseif x == huge then
      return sign, max_field, 0
    elseif x == 0 then
      return sign, 0, 0
    end
    local mantissa, exponent = frexp(x)
    local field = exponent - 1 + bias
    if field <= 0 then
      field, mantissa = 0, round_even(ldexp(x, bias - 1 + mantissa_bits))
    else
      mantissa = round_even((mantissa * 2 - 1) * 2 ^ mantissa_bits)
    end
    if mantissa == 2 ^ mantissa_bits then
      field, mantissa = field + 1, 0
    end
    if field >= max_field then
      return sign, max_field, 0
    end
    return sign, field, mantissa
  end

  local function packfloat(parts, x, little, size)
    local bytes = {}
    if size == 4 then
      local sign, field, mantissa = ieee(x, 8, 23)
      local bits = (sign * 256 + field) * 2 ^ 23 + mantissa
      for k = 1, 4 do
        local b = bits % 256
        bytes[little and k or 5 - k] = b
        bits = (bits - b) / 256
      end
    else
      local sign, field, mantissa = ieee(x, 11, 52)
      local low = mantissa % 2 ^ 32
      local high = (sign * 2048 + field) * 2 ^ 20 + (mantissa - low) / 2 ^ 32
      for k = 1, 8 do
        local b
        if k <= 4 then
          b = low % 256
          low = (low - b) / 256
        else
          b = high % 256
          high = (high - b) / 256
        end
        bytes[little and k or 9 - k] = b
      end
    end
    parts[#parts + 1] = char(unpack(bytes))
  end

  -- The byte at `k`, counting from the least significant, of the `size` bytes at `pos`.
  local function byte_at(data, pos, little, size, k)
    return byte(data, little and pos + k - 1 or pos + size - k)
  end

  local function unpackint(data, pos, little, size, signed)
    local count = size < INT_SIZE and size or INT_SIZE
    -- A Lua 5.4 integer is 8 bytes, so its eighth byte holds the sign whatever the option.
    local top = byte_at(data, pos, little, size, count) >= 128
    local negative = top and (signed or size >= INT_SIZE)
    local value = 0
    for k = count, 1, -1 do
      local b = byte_at(data, pos, little, size, k)
      value = value * 256 + (negative and 255 - b or b)
    end
    local fill = signed and negative and 255 or 0
    for k = count + 1, size do
      if byte_at(data, pos, little, size, k) ~= fill then
        error(format("%d-byte integer does not fit into Lua Integer", size), 3)
      end
    end
    if negative then
      return -value - 1
    end
    return value
  end

  local function unpackfloat(data, pos, little, size)
    if size == 4 then
      local bits = unpackint(data, pos, little, 4, false)
      local mantissa = bits % 2 ^ 23
      local field = (bits - mantissa) / 2 ^ 23
      local sign = field >= 256 and -1 or 1
      field = field % 256
      if field == 255 then
        return mantissa == 0 and sign * huge or 0 / 0
      elseif field == 0 then
        return sign * ldexp(mantissa, -149)
      end
      return sign * ldexp(mantissa + 2 ^ 23, field - 150)
    end
    local low = unpackint(data, little and pos or pos + 4, little, 4, false)
    local high = unpackint(data, little and pos + 4 or pos, little, 4, false)
    local mantissa = high % 2 ^ 20 * 2 ^ 32 + low
    local field = floor(high / 2 ^ 20)
    local sign = field >= 2048 and -1 or 1
    field = field % 2048
    if field == 2047 then
      return mantissa == 0 and sign * huge or 0 / 0
    elseif field == 0 then
      return sign * ldexp(mantissa, -1074)
    end
    return sign * ldexp(mantissa + 2 ^ 52, field - 1075)
  end

  -- The message for a missing number, `given` being how many values `pack` received.
  local function expected(value, arg, given)
    local kind = arg - 1 > given and "no value" or type(value)
    argerror(4, arg, "string.pack", "number expected, got " .. kind)
  end

  local function checkinteger(value, arg, given)
    local n = tonumber(value)
    if n == nil then
      expected(value, arg, given)
    elseif n ~= floor(n) or n < -2 ^ 63 or n >= 2 ^ 63 then
      argerror(3, arg, "string.pack", "number has no integer representation")
    end
    return n
  end

  local function checknumber(value, arg, given)
    local n = tonumber(value)
    if n == nil then
      expected(value, arg, given)
    end
    return n
  end

  local function checkstring(value, arg, given)
    local kind = type(value)
    if kind == "number" then
      return tostring(value)
    elseif kind ~= "string" then
      argerror(
        3,
        arg,
        "string.pack",
        "string expected, got " .. (arg - 1 > given and "no value" or kind)
      )
    end
    return value
  end

  function __mobun_string_pack(fmt, ...)
    fmt = checkformat(fmt, "string.pack")
    local values, given = { ... }, select("#", ...)
    local h = header("string.pack")
    local parts, arg, total, i = {}, 1, 0, 1
    while i <= #fmt do
      local kind, size, align
      kind, size, i, align = details(h, fmt, i, total)
      total = total + align + size
      if align > 0 then
        parts[#parts + 1] = rep("\0", align)
      end
      if kind == "int" or kind == "uint" or kind == "float" or kind == "double" then
        arg = arg + 1
        local value = values[arg - 1]
        if kind == "int" then
          local n = checkinteger(value, arg, given)
          if size < INT_SIZE and (n < -2 ^ (size * 8 - 1) or n >= 2 ^ (size * 8 - 1)) then
            argerror(2, arg, "string.pack", "integer overflow")
          end
          packint(parts, n, h.little, size, true)
        elseif kind == "uint" then
          local n = checkinteger(value, arg, given)
          if size < INT_SIZE and (n < 0 or n >= 2 ^ (size * 8)) then
            argerror(2, arg, "string.pack", "unsigned overflow")
          end
          packint(parts, n, h.little, size, false)
        else
          packfloat(parts, checknumber(value, arg, given), h.little, size)
        end
      elseif kind == "char" or kind == "string" or kind == "zstr" then
        arg = arg + 1
        local s = checkstring(values[arg - 1], arg, given)
        local length = #s
        if kind == "char" then
          if length > size then
            argerror(2, arg, "string.pack", "string longer than given size")
          end
          parts[#parts + 1] = s .. rep("\0", size - length)
        elseif kind == "string" then
          if size < INT_SIZE and length >= 2 ^ (size * 8) then
            argerror(2, arg, "string.pack", "string length does not fit in given size")
          end
          packint(parts, length, h.little, size, false)
          parts[#parts + 1] = s
          total = total + length
        else
          if find(s, "\0", 1, true) then
            argerror(2, arg, "string.pack", "string contains zeros")
          end
          parts[#parts + 1] = s .. "\0"
          total = total + length + 1
        end
      elseif kind == "padding" then
        parts[#parts + 1] = "\0"
      end
    end
    return concat(parts)
  end

  function __mobun_string_packsize(fmt)
    fmt = checkformat(fmt, "string.packsize")
    local h = header("string.packsize")
    local total, i = 0, 1
    while i <= #fmt do
      local kind, size, align
      kind, size, i, align = details(h, fmt, i, total)
      if kind == "string" or kind == "zstr" then
        argerror(2, 1, "string.packsize", "variable-length format")
      end
      total = total + align + size
    end
    return total
  end

  function __mobun_string_unpack(fmt, data, init)
    fmt = checkformat(fmt, "string.unpack")
    local kind = type(data)
    if kind == "number" then
      data = tostring(data)
    elseif kind ~= "string" then
      argerror(2, 2, "string.unpack", "string expected, got " .. kind)
    end
    local length = #data
    local pos = 1
    if init ~= nil then
      pos = tonumber(init)
      if pos == nil then
        argerror(2, 3, "string.unpack", "number expected, got " .. type(init))
      elseif pos ~= floor(pos) then
        argerror(2, 3, "string.unpack", "number has no integer representation")
      elseif pos <= 0 then
        pos = pos == 0 and 1 or pos < -length and 1 or length + pos + 1
      end
    end
    pos = pos - 1
    if pos > length then
      argerror(2, 3, "string.unpack", "initial position out of string")
    end
    local h = header("string.unpack")
    local results, i = {}, 1
    while i <= #fmt do
      local size, align
      kind, size, i, align = details(h, fmt, i, pos)
      if align + size > length - pos then
        argerror(2, 2, "string.unpack", "data string too short")
      end
      pos = pos + align
      local at = pos + 1
      if kind == "int" or kind == "uint" then
        results[#results + 1] = unpackint(data, at, h.little, size, kind == "int")
      elseif kind == "float" or kind == "double" then
        results[#results + 1] = unpackfloat(data, at, h.little, size)
      elseif kind == "char" then
        results[#results + 1] = sub(data, at, pos + size)
      elseif kind == "string" then
        local count = unpackint(data, at, h.little, size, false)
        if count > length - pos - size then
          argerror(2, 2, "string.unpack", "data string too short")
        end
        results[#results + 1] = sub(data, at + size, pos + size + count)
        pos = pos + count
      elseif kind == "zstr" then
        local zero = find(data, "\0", at, true)
        if zero == nil then
          argerror(2, 2, "string.unpack", "unfinished string for format 'z'")
        end
        results[#results + 1] = sub(data, at, zero - 1)
        pos = zero
      end
      pos = pos + size
    end
    results[#results + 1] = pos + 1
    return unpack(results, 1, #results)
  end
end
