package parameter

import (
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestParameterList_Compact(t *testing.T) {
	t.Parallel()

	a, err := New().Name("a").Type(TypeText).Build()
	require.NoError(t, err)
	b, err := New().Name("b").Type(TypeText).Build()
	require.NoError(t, err)

	l := NewParameterList([]*Parameter{nil, a, nil, b})
	got := l.Compact()
	assert.Equal(t, []*Parameter{a, b}, []*Parameter(*got))
	assert.Equal(t, 4, l.Len(), "the original is not modified")

	var nilList *ParameterList
	empty := nilList.Compact()
	require.NotNil(t, empty)
	assert.Zero(t, empty.Len())
}

func TestParameterList_WithoutPrivateValues(t *testing.T) {
	t.Parallel()

	pub, err := New().Name("pub").Type(TypeText).Public(true).DefaultValue("shown").Index(0).Build()
	require.NoError(t, err)
	priv, err := New().Name("priv").Type(TypeChoice).Public(false).DefaultValue("secret").
		Config(map[string]any{"choices": []any{"secret", "other"}}).Index(1).Build()
	require.NoError(t, err)

	l := NewParameterList([]*Parameter{pub, nil, priv})
	got := l.WithoutPrivateValues()
	require.Equal(t, 2, got.Len(), "nil entries are dropped")

	assert.Same(t, pub, (*got)[0], "a public variable is passed on as is")
	assert.Equal(t, priv.ID(), (*got)[1].ID())
	assert.Nil(t, (*got)[1].DefaultValue())
	assert.Equal(t, priv.Config(), (*got)[1].Config(), "the definition is kept")
	assert.Equal(t, "secret", priv.DefaultValue(), "the original is not modified")
	assert.Same(t, priv, (*l)[2], "the original list is not modified")

	var nilList *ParameterList
	empty := nilList.WithoutPrivateValues()
	require.NotNil(t, empty)
	assert.Zero(t, empty.Len())
}
