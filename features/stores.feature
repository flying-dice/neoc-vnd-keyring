Feature: Choose which credential store a script uses
  As someone who runs a program that keeps secrets
  I want to run it against an in-memory store without it touching my real one
  So that a test or a trial run cannot read or replace a credential of mine

  Scenario: NEOC_KEYRING=mock makes store() a mock store
    Given the environment variable NEOC_KEYRING is "mock"
    When this script runs:
      """
      local store = assert(keyring.store())
      local entry = assert(store:entry("example.com", "ada"))
      assert(entry:set_password("in memory"))
      print((entry:get_password()))
      print(entry:delete_credential())
      print((entry:get_password()))
      """
    Then it prints:
      """
      in memory
      true	nil
      nil
      """

  Scenario: With NEOC_KEYRING=mock every store() of a program is one store
    Given the environment variable NEOC_KEYRING is "mock"
    When this script runs:
      """
      assert(assert(assert(keyring.store()):entry("example.com", "ada")):set_password("shared"))
      print((assert(assert(keyring.store()):entry("example.com", "ada")):get_password()))
      print((assert(keyring.mock():entry("example.com", "ada")):get_password()))
      """
    Then it prints:
      """
      shared
      nil
      """

  Scenario: Any other value of NEOC_KEYRING is refused
    Given the environment variable NEOC_KEYRING is "memory"
    When this script runs:
      """
      local store, err = keyring.store()
      print(store, err.kind, err.message)
      """
    Then it prints:
      """
      nil	invalid_input	NEOC_KEYRING is `memory`: the one value it takes is `mock`
      """

  Scenario: An empty NEOC_KEYRING is the platform's store, which a machine without one refuses
    Given this is a Linux machine where no Secret Service can be reached
    And the environment variable NEOC_KEYRING is ""
    When this script runs:
      """
      local store, err = keyring.store()
      print(store, err.kind)
      """
    Then it prints:
      """
      nil	no_store
      """

  Scenario: A Linux machine with no Secret Service has no store
    Given this is a Linux machine where no Secret Service can be reached
    When this script runs:
      """
      local store, err = keyring.store()
      print(store, err.kind)
      print(string.find(err.message, "this machine has no credential store that can be used", 1, true) ~= nil)
      """
    Then it prints:
      """
      nil	no_store
      true
      """
