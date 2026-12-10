package config

import (
	"crypto/rand"
	"crypto/rsa"
	"crypto/x509"
	"encoding/pem"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func rsaKeyPEM(t *testing.T, bits int) string {
	t.Helper()
	key, err := rsa.GenerateKey(rand.Reader, bits)
	require.NoError(t, err)
	der, err := x509.MarshalPKCS8PrivateKey(key)
	require.NoError(t, err)
	return string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: der}))
}

func callerConfig(t *testing.T) *Config {
	t.Helper()
	return &Config{
		AccountsApiAudience:  "https://accounts.example/",
		AccountsApiClientID:  "flow-api",
		AccountsApiTokenURL:  "https://idp.example/oauth/token",
		AccountsApiHost:      "https://accounts.example",
		AccountsApiClientKey: rsaKeyPEM(t, 2048),
	}
}

func TestAccountsServiceCaller_OffWhenNoneSet(t *testing.T) {
	got, err := (&Config{}).AccountsServiceCaller()
	require.NoError(t, err)
	assert.Nil(t, got)
}

func TestAccountsServiceCaller_ParsesAFullSet(t *testing.T) {
	got, err := callerConfig(t).AccountsServiceCaller()
	require.NoError(t, err)
	require.NotNil(t, got)
	assert.Equal(t, "https://idp.example/oauth/token", got.TokenURL)
	assert.Equal(t, "flow-api", got.ClientID)
	assert.Equal(t, "https://accounts.example/", got.Audience)
	assert.NotNil(t, got.Key)
}

func TestAccountsServiceCaller_PartialSetNamesOnlyTheMissingVariables(t *testing.T) {
	c := callerConfig(t)
	c.AccountsApiTokenURL = ""
	c.AccountsApiClientKey = ""

	_, err := c.AccountsServiceCaller()

	require.Error(t, err)
	msg := err.Error()
	assert.Contains(t, msg, "REEARTH_ACCOUNTS_API_TOKEN_URL")
	assert.Contains(t, msg, "REEARTH_ACCOUNTS_API_CLIENT_KEY")
	assert.NotContains(t, msg, "REEARTH_ACCOUNTS_API_AUDIENCE")
	assert.NotContains(t, msg, "flow-api")
	assert.NotContains(t, msg, "accounts.example")
}

func TestAccountsServiceCaller_TokenURLMustBeHTTPSOutsideDev(t *testing.T) {
	for _, raw := range []string{"http://idp.example/oauth/token", "idp.example/oauth/token", "https:///token"} {
		c := callerConfig(t)
		c.AccountsApiTokenURL = raw
		_, err := c.AccountsServiceCaller()
		assert.Error(t, err, raw)
	}

	c := callerConfig(t)
	c.AccountsApiTokenURL = "http://localhost:9000/oauth/token"
	c.Dev = true
	_, err := c.AccountsServiceCaller()
	assert.NoError(t, err, "dev may use a local http token endpoint")
}

func TestAccountsServiceCaller_AccountsHostMustBeHTTPSOutsideDev(t *testing.T) {
	t.Parallel()

	c := callerConfig(t)
	c.AccountsApiHost = "http://accounts.example"
	_, err := c.AccountsServiceCaller()
	assert.ErrorContains(t, err, "REEARTH_ACCOUNTS_API_HOST")

	c = callerConfig(t)
	c.AccountsApiHost = "http://localhost:8090"
	c.Dev = true
	_, err = c.AccountsServiceCaller()
	assert.NoError(t, err, "dev may call a local http accounts API")
}

func TestAccountsServiceCaller_RejectsAnUnusableKeyWithoutEchoingIt(t *testing.T) {
	for name, key := range map[string]string{
		"not PEM":   "not a key",
		"short RSA": rsaKeyPEM(t, 1024),
	} {
		c := callerConfig(t)
		c.AccountsApiClientKey = key
		_, err := c.AccountsServiceCaller()
		require.Error(t, err, name)
		assert.Contains(t, err.Error(), "REEARTH_ACCOUNTS_API_CLIENT_KEY", name)
		assert.NotContains(t, err.Error(), "PRIVATE KEY", name)
		assert.NotContains(t, err.Error(), key, name)
	}
}
