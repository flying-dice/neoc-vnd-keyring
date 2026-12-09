Feature: Keep bytes that are not text
  As a script that holds a key or a token that is not text
  I want to store and read the bytes the store holds
  So that nothing alters them on their way in or out

  Scenario: A secret is the bytes that were stored
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      print(entry:set_secret("\0\255binary\0"))
      local secret = assert(entry:get_secret())
      print(#secret, string.byte(secret, 1, -1))
      """
    Then it prints:
      """
      true	nil
      9	0	255	98	105	110	97	114	121	0
      """

  Scenario: A buffer is stored as the bytes it holds
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      assert(entry:set_secret(buffer.fromstring("raw\0bytes")))
      local secret = assert(entry:get_secret())
      print(#secret, secret == "raw\0bytes")
      """
    Then it prints:
      """
      9	true
      """

  Scenario: Text stored as a password is the same bytes as a secret
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      assert(entry:set_password("plain"))
      print((assert(entry:get_secret())))
      """
    Then it prints:
      """
      plain
      """

  Scenario: A secret that is not text cannot be read as a password
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      assert(entry:set_secret("\0\255binary\0"))
      local password, err = entry:get_password()
      print(password, err.kind, err.message)
      """
    Then it prints:
      """
      nil	bad_encoding	the secret is not UTF-8 text: read it with `get_secret`
      """

  Scenario: The error for a secret does not contain the secret
    When this script runs:
      """
      local entry = assert(keyring.mock():entry("example.com", "key"))
      assert(entry:set_secret("hunter2-\255"))
      local _, err = entry:get_password()
      print(tostring(err))
      """
    Then it does not print "hunter2"
