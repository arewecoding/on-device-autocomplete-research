# RNN and LSTM learning experiments

Small, focused experiments used to understand recurrent networks before building
a real language model.

## Project snapshot

| Question | Answer |
|---|---|
| What is this? | Educational notebooks and PyTorch scripts covering embeddings, vanilla RNNs, LSTMs, sequence prediction, and gradient flow. |
| Why did I do it? | I wanted to see how state and gradients behave through time instead of using `nn.LSTM` without understanding the motivation. |
| Main issue studied | Vanilla recurrent networks struggle to learn dependencies separated by many time steps because gradients can vanish or explode. |
| Outcome | The experiments established the concepts and debugging habits used in the later WikiText and hybrid autocomplete projects. |
| Current status | Completed learning stage. |

## What I explored

- How text or symbolic sequences become embeddings.
- How a recurrent hidden state carries information from one step to the next.
- Next-token training with a vanilla recurrent network.
- Backpropagation through time and the effect of sequence length.
- Short-range versus long-range dependency tasks.
- Direct inspection of gradient magnitudes across time steps.
- How LSTM input, forget, output, and candidate gates change memory behavior.
- Why clipping can help with exploding gradients but does not by itself solve
  vanishing gradients.

## Problems I faced

### It was easy to confuse hidden-state memory with learnable dependency

A recurrent state technically contains information from previous steps, but that
does not mean gradient descent can reliably teach the network to preserve the
right information over a long interval.

### Aggregate loss hid the behavior I wanted to study

A falling training loss did not explain whether the model learned a long-range
signal. The scripts therefore compare short- and long-range examples and inspect
gradients directly.

### Small examples can still be misleading

Toy sequences are useful for debugging, but a model that solves one synthetic
pattern is not automatically a useful language model. This project remained an
educational stage rather than being presented as an autocomplete result.

## What I learned

- Recurrent computation and gradient flow are related but different concepts.
- The repeated Jacobian products in backpropagation through time explain why
  gradients can shrink or grow rapidly.
- LSTM gates provide a more controlled memory path, but training still benefits
  from sensible initialization, truncated BPTT, clipping, and carefully designed
  evaluation.
- Inspecting intermediate tensors and gradients is often more informative than
  staring only at the final loss.

This work led to the
[WikiText BPE and LSTM baseline](../wiki_bpe_lstm/README.md), where the same ideas
were applied to a real corpus and checkpointed language-model training.

## Repository guide

- `language_modelling_basics.ipynb` — introductory language-model concepts.
- `toy_nn.ipynb` — small neural-network exercises.
- `vanilla_RNN.ipynb` — recurrent next-token modelling.
- `rnn_vanishing_gradient_torch.py` — detailed vanilla-RNN gradient experiment.
- `rnn_vanishing_gradient_torch_short_variety.py` — shorter comparison variant.
- `lstm_vanishing_gradient_torch.py` — LSTM version and long-range comparison.

## References

- [Finding Structure in Time](https://doi.org/10.1207/s15516709cog1402_1) —
  classic simple recurrent-network formulation.
- [Learning Long-Term Dependencies with Gradient Descent Is Difficult](https://doi.org/10.1109/72.279181)
  — foundational analysis of long-range gradient difficulty.
- [Long Short-Term Memory](https://doi.org/10.1162/neco.1997.9.8.1735) — original
  LSTM architecture.
- [On the Difficulty of Training Recurrent Neural Networks](https://arxiv.org/abs/1211.5063)
  — analysis of vanishing/exploding gradients and gradient clipping.
- [PyTorch RNN documentation](https://docs.pytorch.org/docs/stable/generated/torch.nn.RNN.html)
  and [PyTorch LSTM documentation](https://docs.pytorch.org/docs/stable/generated/torch.nn.LSTM.html)
  — implementation references for the experiments.

