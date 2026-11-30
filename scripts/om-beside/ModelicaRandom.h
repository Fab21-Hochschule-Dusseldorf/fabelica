/* The prototypes of the random number functions in the simulation runtime's external C library
   (the MSL's Resources/C-Sources/ModelicaRandom.h has them; fabelica's MSL brings no Resources). */
#ifndef MODELICA_RANDOM_H_
#define MODELICA_RANDOM_H_
#include <stdlib.h>
void ModelicaRandom_xorshift64star(int* state_in, int* state_out, double* y);
void ModelicaRandom_xorshift128plus(int* state_in, int* state_out, double* y);
void ModelicaRandom_xorshift1024star(int* state_in, int* state_out, double* y);
void ModelicaRandom_setInternalState_xorshift1024star(int* state, size_t nState, int id);
double ModelicaRandom_impureRandom_xorshift1024star(int id);
int ModelicaRandom_automaticGlobalSeed(double dummy);
void ModelicaRandom_convertRealToIntegers(double d, int* i);
#endif
